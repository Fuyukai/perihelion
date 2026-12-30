//! Plays every segment of the script with and without the fix for text that is off the screen.
//!
//! Usage: pages ROM
//!
//! Lists the pages with text that is lost without the fix, by segment and the byte at which the
//! page ends. Fails if the fix leaves any of them, or changes what the pages say. Pages after a
//! choice are not reached.

use std::{
    collections::BTreeMap, env, error::Error, path::Path, process::ExitCode, sync::Arc, thread,
};

use perihelion_game::{Buttons, Choice, Dice, Game, GameData, Input, Mark, Pending};
use perihelion_rom::Rom;
use perihelion_script::Scene;

const LONGEST_SEGMENT: usize = 60_000;
/// Where the first line starts that is off the screen, and the last character without a picture.
const EDGE: i32 = 188;
const BLANK: u16 = 1;

/// What the player gets to see of a page.
#[derive(Default)]
struct Page {
    text: Vec<u16>,
    parts: usize,
    is_cut_off: bool,
}

/// Pages by segment and the byte at which they end.
type Pages = BTreeMap<(usize, usize), Page>;

fn play(data: &GameData, start: &Game, segment: usize, splits_pages: bool) -> Pages {
    let mut pages = Pages::new();
    let mut game = start.clone();
    game.script.segment = segment;
    let mut last = (0, Vec::new());

    for pass in 0..LONGEST_SEGMENT {
        let input = Input {
            held: Buttons::L,
            splits_pages,
            ..Input::default()
        };
        game.pass(data, input, pass % 2 == 1);

        let failed = matches!(game.pending(data), Pending::Fault(_));
        let Some(dialogue) = game.dialogue() else {
            break;
        };
        if failed || game.script.segment != segment {
            break;
        }

        let glyphs: Vec<_> = dialogue
            .items
            .iter()
            .filter_map(|item| match item.mark {
                Mark::Text(glyph) => Some(glyph),
                _ => None,
            })
            .collect();
        let now = (dialogue.page().end, glyphs);

        if now != last && now.0 != 0 && !now.1.is_empty() {
            let page = pages.entry((segment, now.0)).or_default();
            page.text.extend(now.1.iter().map(|glyph| glyph.code));
            page.parts += 1;
            page.is_cut_off |= now
                .1
                .iter()
                .any(|glyph| glyph.y >= EDGE && glyph.code > BLANK);
        }
        last = now;

        if dialogue.choices().count != 0 && dialogue.is_waiting() {
            break;
        }
    }

    pages
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    let rom = env::args().nth(1).ok_or("the argument is a ROM")?;
    let data = GameData::load(Arc::new(Rom::open(Path::new(&rom))?))?;

    let mut start = Game::at_title(&data, Arc::default(), Dice { state: 1 });
    start.advance(&data, Some(Choice::Start));
    start.advance(&data, Some(Choice::NewGame));
    while start.scene() != Scene::Text && start.pending(&data) == Pending::Nothing {
        start.advance(&data, None);
    }

    let threads = thread::available_parallelism()?.get();
    let segments = data.script.segments().len();
    let play_all = |splits_pages| -> Pages {
        thread::scope(|scope| {
            let workers: Vec<_> = (0..threads)
                .map(|first| {
                    let (data, start) = (&data, &start);
                    scope.spawn(move || -> Pages {
                        (first..segments)
                            .step_by(threads)
                            .flat_map(|segment| play(data, start, segment, splits_pages))
                            .collect()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|worker| worker.join().expect("a segment can be played"))
                .collect()
        })
    };
    let (original, fixed) = (play_all(false), play_all(true));

    let mut is_fixed = original.len() == fixed.len();
    let mut count = 0;
    for (place, page) in &original {
        let same = fixed.get(place).is_some_and(|other| {
            !other.is_cut_off
                && other.text == page.text
                && (other.parts > page.parts) == page.is_cut_off
        });
        if !same {
            println!("NOT FIXED: segment {}, up to byte {}", place.0, place.1);
            is_fixed = false;
        }
        if page.is_cut_off {
            println!("segment {}, up to byte {}", place.0, place.1);
            count += 1;
        }
    }
    println!(
        "{count} of {} pages are cut off without the fix",
        original.len()
    );

    Ok(if is_fixed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
