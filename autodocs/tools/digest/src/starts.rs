//! The scenes that the tools play, and what the player does in them.

use std::{env, error::Error, fs, path::Path, sync::Arc};

use perihelion_game::{
    Buttons, Card, Choice, Dice, Game, GameData, Input, Outcome, Pending, TextSpeed,
};
use perihelion_rom::Rom;
use perihelion_script::Scene;

pub const PASSES: usize = 600;
/// Passes between two touches.
const TOUCH_INTERVAL: usize = 25;

/// Script variables: the enemy that the next battle is against, and whether it starts at once.
const ENEMY: usize = 1174;
const SKIP_ENCOUNTER: usize = 1335;

/// Script variables: the place, and the first part of the money.
const HERE: usize = 1165;
pub const MONEY: usize = 824;
/// A place that sells blueprints of ships, and the script on the way into its shop.
const SHOP_PLACE: i16 = 33;
const SHOP_SCRIPT: u16 = 0x1d3;

/// Script variable: the row of the star system that the player is in.
const STAR_SYSTEM: usize = 1181;
/// A star system with a void gate that leads to three others.
const GATE_SYSTEM: i16 = 2;

/// Loads what the arguments of the program name: the ROM and a save.
pub fn load() -> Result<(GameData, Arc<Card>), Box<dyn Error>> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let [rom, save, ..] = &arguments[..] else {
        return Err("the arguments are a ROM and a save".into());
    };
    let data = GameData::load(Arc::new(Rom::open(Path::new(rom))?))?;
    let card = Arc::new(Card::from_bytes(&fs::read(save)?));

    Ok((data, card))
}

/// Returns the input for a pass, with touches all over the screen.
pub fn input(passes: usize) -> Input {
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

    input
}

/// Returns the game at the start of each scene.
pub fn starts(data: &GameData, card: &Arc<Card>) -> Vec<Game> {
    let logo = Game::new(data, Arc::clone(card), Dice { state: 1 });
    let film = choose(data, &logo, Choice::Wait);
    let silent_film = choose(data, &film, Choice::Wait);
    let last_logos = choose(data, &silent_film, Choice::Wait);

    // Versions without the logos have used the dice before, and end the music of another title.
    let mut fresh = logo.clone();
    fresh.world.dice = Dice { state: 1 };
    let mut title = open(data, &fresh, Scene::Title);
    title.world.sounds.take();
    let opening = choose(data, &title, Choice::Wait);
    let menu = open(data, &title, Scene::TitleMenu);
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

    // A new game has no blueprints yet, so there is something to sell.
    let mut visit = text.clone();
    visit.script.variables[HERE].value = SHOP_PLACE;
    visit.script.variables[MONEY].value = 1;
    let visit = open(data, &visit, Scene::Spaceport);
    let shop = choose(data, &visit, Choice::RunGroup(SHOP_SCRIPT));

    let mut gate = port.clone();
    gate.script.variables[STAR_SYSTEM].value = GATE_SYSTEM;
    let gate = open(data, &gate, Scene::Map4);

    let others = [
        Scene::Config,
        Scene::Status,
        Scene::Ranking,
        Scene::Help,
        Scene::Library,
        Scene::ShipMenu,
        Scene::Formation,
        Scene::CrewEdit,
        Scene::ShipEdit,
        Scene::WeaponEdit,
        Scene::FighterEdit,
    ]
    .map(|scene| open(data, &port, scene));
    let mut starts = vec![
        title, menu, text, saves, port, map, voyage, encounter, battle,
    ];
    starts.extend(results);
    starts.extend(others);
    starts.extend([shop, gate, logo, film, silent_film, last_logos, opening]);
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
