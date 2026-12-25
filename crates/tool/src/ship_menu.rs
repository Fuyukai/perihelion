use std::{error::Error, fs};

use perihelion_game::{DockPage, DockStage, Game, GameData, Menu, ShipMenu};
use perihelion_savestate::Memory;
use perihelion_script::Scene;

use crate::{
    emulated::EmulatedHost,
    port::{leave, report},
    travel::{Replay, numbers},
};

/// Enters the shipyard as in a save state, replays the inputs of a trace, and prints our own.
///
/// The arguments are the same as for the scenes along a route.
pub fn run(replay: &Replay, data: &GameData) -> Result<(), Box<dyn Error>> {
    let recorded = replay.longest_scene()?;
    let mut game = replay.restore(data)?;

    let trace = fs::read_to_string(replay.trace)?;
    let mut lines = trace.lines();
    let start = lines.next().ok_or("the trace is empty")?;
    let [page, record, clock] = numbers(start)?[..] else {
        return Err("the first line of the trace is not complete".into());
    };
    game.world.dock.page = match page {
        0 => DockPage::Yard,
        2 => DockPage::Fleet,
        _ => DockPage::Refit,
    };
    game.world.dock.record = usize::try_from(record)?;
    game.world.clock = u32::try_from(clock)?;
    game.enter(data, Scene::ShipMenu);
    while !game.is_live() {
        if game.advance(data, None).step.is_none() {
            return Err("the scene does not start".into());
        }
    }
    println!("{start}");

    eprintln!("the original drew {} pictures", recorded.len());
    replay.follow(data, &mut game, lines, &recorded, |game| {
        game.ship_menu().map(|menu| describe(game, menu))
    })?;

    if let Some(state) = replay.after {
        let original = EmulatedHost::new(Memory::open(state)?);
        leave(data, &mut game);
        report(data, &game, &original);
    }

    Ok(())
}

/// Describes the state of the shipyard in the words of the trace.
fn describe(game: &Game, menu: &ShipMenu) -> String {
    let stage = match menu.stage {
        DockStage::Idle => 0,
        DockStage::FlipOut => 3,
        DockStage::FlipIn => 4,
        DockStage::Ask => 5,
        DockStage::Answer => 6,
        DockStage::Switch => 7,
        DockStage::Open => 8,
    };
    let inquiry = menu.inquiry.filter(|_| matches!(stage, 5 | 6)).map_or_else(
        || "None".to_owned(),
        |inquiry| {
            let answer = i32::from(inquiry.answer == Some(true));
            format!("{} {answer} {:.4}", inquiry.question as i32, inquiry.slide)
        },
    );
    let dock = &game.world.dock;
    let [lower, upper] = menu.blends;

    format!(
        "page={} stage={stage} inquiry={inquiry} blends={lower},{upper} rows={} selected={} class={} key={} \
         menus={},{} drag={} position={} target={:.4} credits={} price={} spent={:?} returned={:?} \
         name={} drawing={} model={} distance={} leaving={} clock={}",
        dock_page(menu.page),
        menu.row_count(),
        menu.selected,
        menu.order.class.unwrap_or(5),
        menu.order.key as i32,
        i32::from(menu.order.key_menu == Menu::Open),
        i32::from(menu.order.class_menu == Menu::Open),
        i32::from(menu.scroller.is_dragged()),
        menu.scroller.position,
        menu.scroller.target,
        menu.credits,
        dock.price,
        dock.bill.spent,
        dock.bill.returned,
        name(menu),
        i32::from(menu.shows_drawing),
        menu.next_model.unwrap_or(-1),
        menu.distance,
        i32::from(game.is_leaving()),
        game.world.clock,
    )
}

const fn dock_page(page: DockPage) -> i32 {
    match page {
        DockPage::Yard => 0,
        DockPage::Naming => 1,
        DockPage::Fleet => 2,
        DockPage::Refit => 3,
    }
}

/// Returns the characters of the name that the player enters, in hexadecimal.
fn name(menu: &ShipMenu) -> String {
    let codes = menu.naming.name.iter();
    codes.map(|code| format!("{code:02x}")).collect()
}
