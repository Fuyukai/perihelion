use std::{error::Error, fs, path::Path, sync::Arc};

use perihelion_game::{Buttons, Game, GameData, Input, StarMap, Voyage, World};
use perihelion_savestate::Memory;
use perihelion_script::Scene;
use perihelion_view::{GameView, Moment};

use crate::{
    emulated::EmulatedHost,
    recording::{compare, pixels, recorded_scene, recorded_scenes},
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
}

impl Replay<'_> {
    /// Enters the scene as in a save state, replays the inputs of a trace, and prints our own.
    ///
    /// Both have a line with the clock, the random numbers, and the distances along the
    /// route at the start, and then one for each pass. If `pictures` names a directory, it
    /// receives the screen that each pass draws, named after the pass. Differences from the
    /// recorded geometry commands go to the standard error stream.
    pub fn run(self, data: &GameData) -> Result<(), Box<dyn Error>> {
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
        let mut view = GameView::new(data)?;

        let original = EmulatedHost::new(Memory::open(self.state)?);
        let mut game = Game::new(data, Arc::default());
        game.script = original.script_state();
        original.restore(data, &mut game.world);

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
            game.pass(data, input, phase == 1);

            let state = if let Some(map) = game.map().filter(|_| self.scene == Scene::Map3) {
                describe_map(&game.world, map)
            } else if let Some(voyage) = game.voyage() {
                describe_voyage(&game.world, voyage)
            } else {
                return Ok(());
            };
            println!("{shown} | {state}");

            let layer = usize::from(phase == 0);
            if let Some(original) = recorded.get(index) {
                compare(index, original, &view.commands(data, &game, layer)?);
            }

            if let Some(directory) = self.pictures {
                let moments = [0, 1].map(|at| (at == layer).then_some(Moment::Now));
                let frames = view.draw(data, &game, moments)?;
                for frame in frames.iter().flatten() {
                    fs::write(directory.join(format!("{index:05}.rgb")), pixels(frame))?;
                }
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

/// Reads the numbers in a line, whose first word is a name.
pub fn numbers(line: &str) -> Result<Vec<i64>, std::num::ParseIntError> {
    line.split_whitespace().skip(1).map(str::parse).collect()
}
