//! Plays every segment of the script, and lists the pages that the port shows in parts.
//!
//! Usage: pages ROM
//!
//! The original loses the text of these pages below the edge of the screen. Each is given by its
//! segment and the byte at which it ends. Fails if any text is still off the screen. Pages after a
//! choice are not reached.

use std::{
    collections::BTreeMap, env, error::Error, path::Path, process::ExitCode, sync::Arc, thread,
};

use perihelion_game::{Buttons, Choice, Dice, Game, GameData, Glyph, Input, Mark, Pending};
use perihelion_rom::Rom;
use perihelion_script::Scene;

const LONGEST_SEGMENT: usize = 60_000;
/// Where the first line starts that is off the screen, and the last character without a picture.
const EDGE: i32 = 188;
const BLANK: u16 = 1;

/// What the player gets to see of a page.
#[derive(Default)]
struct Page {
    parts: Vec<Vec<Glyph>>,
    is_cut_off: bool,
}

/// Pages by segment and the byte at which they end.
type Pages = BTreeMap<(usize, usize), Page>;

fn play(data: &GameData, start: &Game, segment: usize) -> Pages {
    let mut pages = Pages::new();
    let mut game = start.clone();
    game.script.segment = segment;
    let mut last = (0, Vec::new());

    for pass in 0..LONGEST_SEGMENT {
        let input = Input {
            held: Buttons::L,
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
            // Some segments start over, and show the same again.
            if !page.parts.contains(&now.1) {
                page.parts.push(now.1.clone());
            }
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
    let pages: Pages = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|first| {
                let (data, start) = (&data, &start);
                scope.spawn(move || -> Pages {
                    (first..segments)
                        .step_by(threads)
                        .flat_map(|segment| play(data, start, segment))
                        .collect()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a segment can be played"))
            .collect()
    });

    for ((segment, end), page) in pages.iter().filter(|(_, page)| page.parts.len() > 1) {
        println!(
            "segment {segment}, up to byte {end}: {} parts",
            page.parts.len()
        );
    }
    let split = pages.values().filter(|page| page.parts.len() > 1).count();
    let cut_off = pages.values().filter(|page| page.is_cut_off).count();
    println!(
        "{split} of {} pages are shown in parts, {cut_off} are cut off",
        pages.len()
    );

    Ok(if cut_off == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
