//! Opens every scene from a save, and prints a digest of what each one shows.
//!
//! Two versions of the program that behave alike print the same digests.

use std::{
    env,
    error::Error,
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use perihelion_game::{
    Buttons, Card, Choice, Dice, Game, GameData, Input, Outcome, Pending, TextSpeed,
};
use perihelion_rom::Rom;
use perihelion_script::Scene;
use perihelion_view::{GameView, Moment};

const PASSES: usize = 600;
/// Passes between two touches.
const TOUCH_INTERVAL: usize = 25;
/// Passes between two looks at the whole state, which take long.
const STATE_INTERVAL: usize = 20;

/// Script variables: the enemy that the next battle is against, and whether it starts at once.
const ENEMY: usize = 1174;
const SKIP_ENCOUNTER: usize = 1335;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let [rom, save] = &arguments[..] else {
        return Err("usage: digest ROM SAVE".into());
    };
    let data = GameData::load(Arc::new(Rom::open(Path::new(rom))?))?;
    let card = Arc::new(Card::from_bytes(&fs::read(save)?));

    let starts = starts(&data, &card);
    let lines: Vec<_> = thread::scope(|scope| {
        let runs: Vec<_> = starts
            .into_iter()
            .map(|game| scope.spawn(|| play(&data, game)))
            .collect();
        runs.into_iter().map(|run| run.join()).collect()
    });
    for line in lines {
        println!("{}", line.map_err(|_| "a scene could not be played")?);
    }

    Ok(())
}

/// Returns the game at the start of each scene.
fn starts(data: &GameData, card: &Arc<Card>) -> Vec<Game> {
    let new = Game::new(data, Arc::clone(card), Dice { state: 1 });
    let menu = open(data, &new, Scene::TitleMenu);
    let text = choose(data, &menu, Choice::NewGame);
    let saves = choose(data, &menu, Choice::LoadGame);
    let port = choose(data, &saves, Choice::Load(0));
    let map = choose(data, &port, Choice::Depart);

    let pick = choices(data, &map)
        .into_iter()
        .find(|choice| matches!(choice, Choice::Pick(_)));
    let picked = pick.map_or_else(|| map.clone(), |pick| choose(data, &map, pick));
    let voyage = choose(data, &picked, Choice::Launch);

    let mut meeting = port.clone();
    meeting.script.variables[ENEMY].value = 1;
    meeting.script.variables[SKIP_ENCOUNTER].value = 0;
    let encounter = open(data, &meeting, Scene::Encounter);
    let battle = choose(data, &encounter, Choice::Battle);

    let results = [Outcome::Victory, Outcome::Defeat]
        .map(|outcome| choose(data, &battle, Choice::EndBattle(outcome)));

    let others = [Scene::Config, Scene::Library].map(|scene| open(data, &port, scene));
    let mut starts = vec![new, menu, text, saves, port, map, voyage, encounter, battle];
    starts.extend(results);
    starts.extend(others);
    starts
}

fn choices(data: &GameData, game: &Game) -> Vec<Choice> {
    match game.pending(data) {
        Pending::Choice(choices) => choices,
        _ => Vec::new(),
    }
}

fn open(data: &GameData, game: &Game, scene: Scene) -> Game {
    let mut game = game.clone();
    game.enter(data, scene);
    settle(data, game)
}

fn choose(data: &GameData, game: &Game, choice: Choice) -> Game {
    let mut game = game.clone();
    game.advance(data, Some(choice));
    settle(data, game)
}

/// Runs scripts until the player is needed, or until the dialogue scene can show them.
fn settle(data: &GameData, mut game: Game) -> Game {
    while game.pending(data) == Pending::Nothing && game.dialogue().is_none() {
        game.advance(data, None);
    }

    game
}

/// Plays a scene until it ends or has had enough passes, with touches all over the screen.
fn play(data: &GameData, mut game: Game) -> String {
    let scene = game.scene();
    let mut view = GameView::new(data).expect("the pictures are in the ROM");
    let mut digest = DefaultHasher::new();
    let mut drawing = Duration::ZERO;
    let mut passes = 0;

    while passes < PASSES && game.scene() == scene {
        let mut input = Input {
            text_speed: TextSpeed::Fast,
            ..Input::default()
        };
        if passes % TOUCH_INTERVAL == TOUCH_INTERVAL - 1 {
            let touch = (passes / TOUCH_INTERVAL) as i32;
            input.tap = Some([touch * 67 % 256, touch * 43 % 192]);
            input.touch = input.tap;
            input.pressed = [Buttons::A, Buttons::L, Buttons::UP][passes / TOUCH_INTERVAL % 3];
        }

        let layer = (passes + 1) % 2;
        game.pass(data, input, layer == 0);
        format!("{:?}", game.world.sounds.take()).hash(&mut digest);

        let start = Instant::now();
        let screens = view.draw(
            data,
            &game,
            [0, 1].map(|at| (at == layer).then_some(Moment::Now)),
        );
        drawing += start.elapsed();
        match screens {
            Ok(screens) => {
                for screen in screens.iter().flatten() {
                    screen.drawn().for_each(|colour| colour.hash(&mut digest));
                }
            }
            Err(problem) => problem.to_string().hash(&mut digest),
        }
        if passes % STATE_INTERVAL == 0 {
            format!("{:?}{:?}", game.script, game.world).hash(&mut digest);
        }
        passes += 1;
    }

    let time = drawing.as_secs_f64() * 1000.0 / passes.max(1) as f64;
    format!("{scene} {passes} {:016x} | {time:.2} ms", digest.finish())
}
