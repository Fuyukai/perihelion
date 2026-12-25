use std::{error::Error, fs};

use perihelion_game::{BlueprintKind, BlueprintShop, Game, GameData, ShopStage};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    recording::recorded_library,
    travel::{Replay, numbers},
};

/// Opens a shop for blueprints as in a save state, replays the inputs of a trace, and prints our
/// own.
///
/// The arguments are the same as for the scenes along a route, but the save state has to be from
/// inside the scene.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [kind, clock] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.blueprints = match kind {
        0 => BlueprintKind::Ships,
        1 => BlueprintKind::Fighters,
        _ => BlueprintKind::Modules,
    };
    game.world.clock = u32::try_from(clock)?;
    let starts_above = trace
        .lines()
        .nth(1)
        .is_some_and(|line| line.starts_with("in 0"));
    let recorded = replay
        .recording
        .map(|prefix| recorded_library(prefix, starts_above))
        .transpose()?
        .unwrap_or_default();
    game.enter(data, Scene::Plan);
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.blueprint_shop().map(|shop| describe(game, shop))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the shop in the words of the trace.
fn describe(game: &Game, shop: &BlueprintShop) -> String {
    let stage = match shop.stage {
        ShopStage::Idle => 0,
        ShopStage::Ask => 5,
        ShopStage::Answer | ShopStage::Over => 6,
    };
    let inquiry = shop.inquiry.filter(|_| stage != 0).map_or_else(
        || "None".to_owned(),
        |inquiry| {
            let answer = i32::from(inquiry.answer == Some(true));
            format!("{} {answer} {:.4}", inquiry.question as i32, inquiry.slide)
        },
    );
    let stock: Vec<_> = shop
        .stock
        .iter()
        .map(|blueprint| {
            let mark = if blueprint.is_ticked { "*" } else { "" };
            format!("{}{mark}", blueprint.row)
        })
        .collect();
    let scroller = &shop.scroller;

    format!(
        "stage={stage} inquiry={inquiry} stock={} selected={} total={} credits={} drag={} position={} \
         target={:.4} distance={} spin={} leaving={} clock={}",
        stock.join(" "),
        shop.selected,
        shop.total,
        shop.credits,
        i32::from(scroller.is_dragged()),
        scroller.position,
        scroller.target,
        shop.next_distance,
        shop.spin,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}
