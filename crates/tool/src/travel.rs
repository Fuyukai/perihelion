use std::{error::Error, fs, path::Path, sync::Arc};

use perihelion_game::{
    Blueprint, Buttons, Dice, Game, GameData, Hold, Input, POST_COUNT, SHIP_COUNT, Ship, StarMap,
    Voyage, World,
};
use perihelion_graphics::Command;
use perihelion_savestate::Memory;
use perihelion_script::Scene;
use perihelion_view::{GameView, Renderer};

use crate::{
    emulated::EmulatedHost,
    recording::{compare, pixels, recorded_scene, recorded_scenes},
    sound::SoundList,
};

/// What to compare with the original.
pub struct Replay<'argument> {
    /// The star map or the voyage.
    pub scene: Scene,
    /// Save state of the original from just before it entered the scene.
    pub state: &'argument Path,
    /// Trace of the original.
    pub trace: &'argument Path,
    /// Directory that receives pictures.
    pub pictures: Option<&'argument Path>,
    /// Recording of the original's geometry.
    pub recording: Option<&'argument str>,
    /// Save state of the original from after the scene.
    pub after: Option<&'argument Path>,
    /// Passes that the original takes to use its card.
    pub delay: u32,
    /// File that receives what is to be heard.
    pub sounds: Option<&'argument Path>,
}

impl Replay<'_> {
    /// Enters the scene as in a save state, replays the inputs of a trace, and prints our own.
    ///
    /// Both have a line with the clock, the random numbers, and the distances along the
    /// route at the start, and then one for each pass. If `pictures` names a directory, it
    /// receives the screen that each pass draws, named after the pass. Differences from the
    /// recorded geometry commands go to the standard error stream.
    pub fn run(&self, data: &GameData) -> Result<(), Box<dyn Error>> {
        let recorded = self
            .recording
            .map(|prefix| match self.scene {
                Scene::Navi => recorded_scene(prefix),
                _ => Ok(recorded_scenes(prefix)?
                    .into_iter()
                    .nth(1)
                    .unwrap_or_default()),
            })
            .transpose()?
            .unwrap_or_default();
        let mut game = self.restore(data)?;

        let trace = fs::read_to_string(self.trace)?;
        let mut lines = trace.lines();
        let start = lines.next().ok_or("the trace is empty")?;
        let start_numbers = numbers(start)?;
        let [clock, dice, legs @ ..] = &start_numbers[..] else {
            return Err("the trace does not start with the clock and the dice".into());
        };
        game.world.clock = u32::try_from(*clock)?;
        for (leg, value) in game.world.route.legs.iter_mut().zip(legs) {
            *leg = i32::try_from(*value)?;
        }
        game.world.dice.state = dice.cast_unsigned();
        game.enter(data, self.scene);
        println!("{start}");

        self.follow(data, &mut game, lines, &recorded, |game| {
            if let Some(map) = game.map().filter(|_| self.scene == Scene::Map3) {
                return Some(describe_map(&game.world, map));
            }
            let voyage = game.voyage()?;
            Some(describe_voyage(&game.world, voyage))
        })
    }

    /// Returns a game with the variables and tables of the save state.
    pub fn restore(&self, data: &GameData) -> Result<Game, Box<dyn Error>> {
        let original = EmulatedHost::new(Memory::open(self.state)?);
        let mut game = Game::at_title(data, Arc::default(), Dice { state: 1 });

        game.script = original.script_state();
        original.restore(data, &mut game.world);
        game.world.card_delay = self.delay;
        game.world.sounds.take();
        Ok(game)
    }

    /// Reads the longest scene of the recording, if there is one.
    pub fn longest_scene(&self) -> Result<Vec<Vec<Command>>, Box<dyn Error>> {
        let scenes = self.recording.map(recorded_scenes).transpose()?;
        let longest = scenes.and_then(|scenes| scenes.into_iter().max_by_key(Vec::len));
        Ok(longest.unwrap_or_default())
    }

    /// Replays the passes of a trace in a scene that has just started, and prints our own.
    ///
    /// This ends early once `describe` finds that the scene is over. It complains if the choices
    /// that the scene reports do not do the same to the player's ships and to the blueprints in a shop as the touches did.
    pub fn follow<'line>(
        &self,
        data: &GameData,
        game: &mut Game,
        lines: impl Iterator<Item = &'line str>,
        recorded: &[Vec<Command>],
        describe: impl Fn(&Game) -> Option<String>,
    ) -> Result<(), Box<dyn Error>> {
        let mut view = GameView::new(data)?;
        let mut sounds = self.sounds.map(SoundList::create).transpose()?;
        if let Some(sounds) = &mut sounds {
            sounds.note("start", game)?;
        }

        let mut retold = game.clone();
        for (index, line) in lines.enumerate() {
            let shown = line.split(" | ").next().unwrap_or_default();
            let [phase, pressed, held, tap_x, tap_y, x, y] = numbers(shown)?[..] else {
                return Err("a line of the trace has no input".into());
            };
            let point = |x: i64, y: i64| (y != -1).then_some([x as i32, y as i32]);

            let input = Input {
                pressed: Buttons(u16::try_from(pressed)?),
                held: Buttons(u16::try_from(held)?),
                tap: point(tap_x, tap_y),
                touch: point(x, y),
                ..Input::default()
            };
            let events = game.pass(data, input, phase == 1);
            for event in &events {
                retold.advance(data, event.choice);
            }
            if !events.is_empty() && belongings(data, &retold) != belongings(data, game) {
                eprintln!("the choices up to pass {index} do something else");
            }
            if let Some(sounds) = &mut sounds {
                sounds.note(index, game)?;
            }

            let Some(state) = describe(game) else {
                break;
            };
            println!("{shown} | {state}");

            let layer = usize::from(phase == 0);
            if let Some(original) = recorded.get(index) {
                compare(index, original, &view.commands(data, game, layer)?);
            }

            if let Some(directory) = self.pictures
                && view.step(data, game, layer, Renderer::Software)?
                && let Some(frame) = view.frame(layer)
            {
                fs::write(directory.join(format!("{index:05}.rgb")), pixels(frame))?;
            }
        }

        Ok(())
    }
}

/// Describes the state of the map in the words of the trace.
fn describe_map(world: &World, map: &StarMap) -> String {
    let route = &world.route;

    format!(
        "remaining={} nodes={:?} legs={:?} depth={} target={} fleet={:?} clock={} dice={}",
        map.remaining,
        &route.nodes[..route.length + 1],
        &route.legs[..route.length],
        map.depth,
        map.target,
        map.fleet,
        world.clock,
        world.dice.state.cast_signed(),
    )
}

/// Describes the state of a voyage in the words of the trace.
fn describe_voyage(world: &World, voyage: &Voyage) -> String {
    let route = &world.route;

    format!(
        "distance={} pace={:08x} remaining={:08x} hurrying={} passes={} nodes={:?} legs={:?} fleet={} film={} clock={} dice={}",
        voyage.distance,
        voyage.pace.to_bits(),
        voyage.remaining.to_bits(),
        i32::from(voyage.is_hurrying),
        voyage.passes,
        &route.nodes[..route.length],
        &route.legs[..route.length],
        i32::from(world.shows_fleet),
        i32::from(!world.shows_outside),
        world.clock,
        world.dice.state.cast_signed(),
    )
}

/// Everything that choices can change: the player's ships, blueprints in a shop, the crew, and the
/// modules, weapons, and fighters of the ship that is remodeled, each module with its place if it
/// has one, and the fighters with their number.
type Belongings = (
    Vec<Option<Ship>>,
    Vec<Blueprint>,
    [i32; POST_COUNT],
    Vec<(i32, Option<[i32; 2]>)>,
    Vec<Option<i32>>,
    Option<(Option<i32>, i32)>,
);

/// Returns what the player's choices have led to.
fn belongings(data: &GameData, game: &Game) -> Belongings {
    let ships = (0..SHIP_COUNT).map(|record| game.world.ship(data, record));
    let stock = game.blueprint_shop().map(|shop| shop.stock.clone());

    let modules = game.module_editor().map(|editor| {
        let fittings = editor.fittings.iter().map(|fitting| {
            // The player can change their mind about one that they hold.
            let place = (fitting.hold == Hold::Fixed).then_some(fitting.position);
            (fitting.module.number, place)
        });
        fittings.collect()
    });
    let weapons = game.weapon_editor().map(|editor| {
        let weapons = editor.slots.iter().map(|slot| slot.weapon);
        weapons
            .map(|weapon| weapon.map(|weapon| weapon.number))
            .collect()
    });

    let fighters = game.fighter_editor().map(|editor| {
        let number = editor.fighters.map(|fighter| fighter.number);
        (number, editor.count)
    });

    (
        ships.collect(),
        stock.unwrap_or_default(),
        game.world.crew,
        modules.unwrap_or_default(),
        weapons.unwrap_or_default(),
        fighters,
    )
}

/// Reads the numbers in a line, whose first word is a name.
pub fn numbers(line: &str) -> Result<Vec<i64>, std::num::ParseIntError> {
    line.split_whitespace().skip(1).map(str::parse).collect()
}
