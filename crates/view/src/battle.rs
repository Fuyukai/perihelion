use std::sync::Arc;

use perihelion_game::{
    Battle, BattleEvent, Board, Crew, Foe, Game, GameData, Key, Retreat, Vessel, Weapon,
};
use perihelion_graphics::{Backdrop, Command, Fade, Object, Picture, Plane, SpriteSheet, Window};

use crate::{
    Shot, ViewError,
    battlefield::BattleCast,
    glints::GlintView,
    monitor::Monitor,
    panel::{number, paint, pairs},
    props::parse,
    sky::UPPER,
    stage::load,
};

const LABEL_PRIORITY: u8 = 0;
const PANEL_PRIORITY: u8 = 1;
const LABEL_BANK: u8 = 8;
const PANEL_BANK: u8 = 0;

/// Draws a battle.
#[derive(Debug)]
pub struct BattleView {
    panel: Backdrop,
    labels: Backdrop,
    melee: Backdrop,
    signs: SpriteSheet,
    glints: GlintView,
    monitor: Monitor,
    /// Portraits of the leaders of both crews, by their numbers.
    portraits: [Option<(i32, Backdrop)>; 2],
    cast: Option<Box<BattleCast>>,
}

impl BattleView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        let signs = "/data/Cg/Obd/W000OBJ.obd".to_owned();

        Ok(Self {
            panel: load(data, "W000BG1")?,
            labels: load_labels(data)?,
            melee: load(data, "W001BG1")?,
            signs: parse(data, signs, SpriteSheet::parse)?,
            glints: GlintView::new(data)?,
            monitor: Monitor::default(),
            portraits: [None, None],
            cast: None,
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        battle: &Battle,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        /// How many pictures the monitor in the cockpit is behind.
        const DELAY: usize = 1;

        let commands = self.commands(data, game, battle, layer)?;
        self.meet(data, battle)?;
        let scene = self.cast.as_mut().map(|cast| {
            let relay = if layer == UPPER {
                None
            } else {
                cast.show_monitor(&self.monitor, DELAY)
            };
            cast.record(commands, game.world.clock, battle, layer)
                .with_relay(relay)
        });

        let glitter = (layer == UPPER && !battle.shows_melee())
            .then(|| self.glints.glitter(&battle.glints, layer))
            .flatten();
        Ok(Shot::new(scene, self.picture(battle, layer)).with_glitter(glitter))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        battle: &Battle,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let (world, field) = (&game.world, &battle.battlefield);
        let mut cast = match self.cast.take() {
            Some(cast) if cast.is_for(world.area, field) => cast,
            _ => Box::new(BattleCast::load(data, world.area, field)?),
        };
        cast.refit(data, field)?;
        cast.change_place(data, battle)?;

        let mut commands = cast.commands(world, battle, layer);
        commands.push(Command::Swap);
        self.cast = Some(cast);
        Ok(commands)
    }

    /// Keeps the upper screen, on which later ones depend.
    pub fn watch(&mut self, shot: &Arc<Shot>, clock: u32) {
        /// Passes of the main loop for each picture of the upper screen.
        const PASSES: u32 = 2;

        self.glints.watch(shot, UPPER);
        self.monitor.watch(shot, clock * PASSES);
    }

    /// Returns what a screen shows apart from the scene in three dimensions.
    fn picture(&self, battle: &Battle, layer: usize) -> Picture {
        if battle.shows_melee() {
            return self.crews(battle, layer);
        }

        if layer == UPPER {
            self.upper(battle)
        } else {
            self.lower(battle)
        }
    }

    /// Loads the portraits for a melee.
    fn meet(&mut self, data: &GameData, battle: &Battle) -> Result<(), ViewError> {
        if !battle.shows_melee() {
            return Ok(());
        }

        for (portrait, crew) in self.portraits.iter_mut().zip(battle.board.crews) {
            let number = crew.portrait;
            if portrait.as_ref().is_none_or(|(shown, _)| *shown != number) {
                *portrait = Some((number, load(data, &format!("FACE{number:03}BG"))?));
            }
        }
        Ok(())
    }

    fn upper(&self, battle: &Battle) -> Picture {
        /// How bright signs and what is behind them are.
        const SIGN_GLOW: [i32; 2] = [5, 16];

        let mut picture = Picture {
            object_tiles: self.signs.tiles.clone(),
            object_glow: Some(SIGN_GLOW),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.signs.palette);
        picture.plane_palette.load(LABEL_BANK, &self.labels.palette);

        let plane = match battle.event {
            Some(event) => self.event(event),
            None => {
                if !battle.is_boarding() {
                    picture.objects = self.field(battle);
                }
                self.labels(&battle.board)
            }
        };
        picture.planes = vec![(plane, Fade::default())];
        self.glints.add_to(&mut picture, &battle.glints, UPPER);
        picture
    }

    /// Returns the plane that names what happens during an event.
    fn event(&self, event: BattleEvent) -> Plane {
        const OWN: [i32; 2] = [0x16, 2];
        const OWN_NAME: [i32; 2] = [0x17, 4];
        const OWN_FRAME: i32 = 0x8f;
        const ENEMY: [i32; 2] = [3, 2];
        const ENEMY_NAME: [i32; 2] = [4, 4];
        const ENEMY_FRAME: i32 = 0x92;
        const NAMES: i32 = 0xe1;

        let mut plane = self.labels.plane(LABEL_PRIORITY, LABEL_BANK);
        plane.window = Some(Window::Within([24..239, 16..55]));

        if let Some(label) = event.label {
            let (frame, at, name_at) = if label.is_enemy {
                (ENEMY_FRAME, ENEMY, ENEMY_NAME)
            } else {
                (OWN_FRAME, OWN, OWN_NAME)
            };
            paint(&self.labels, &mut plane, frame + label.weakness, 0, at);
            paint(&self.labels, &mut plane, NAMES + label.name, 0, name_at);
        }
        plane
    }

    /// Returns the signs for where everyone is on the battlefield.
    fn field(&self, battle: &Battle) -> Vec<Object> {
        const PLAYER: usize = 14;
        const ENEMY: usize = 15;
        const FIGHTERS: usize = 7;
        const ENEMY_FIGHTERS: usize = 8;
        const REACH: usize = 9;
        const TOP: i32 = 6;
        const LENGTH: i32 = 6000;
        const WIDTH: i32 = 288;
        const LEFT: i32 = -16;

        let field = battle.board.field;
        let way = |place: i32| place * WIDTH / LENGTH;
        let from_left = |place: i32| LEFT + way(place);
        let from_right = |place: i32| WIDTH + LEFT - way(place);

        let signs = [
            Some((PLAYER, from_left(field.player))),
            field.fighters.map(|place| (FIGHTERS, from_left(place))),
            field.enemy.map(|place| (ENEMY, from_right(place))),
            field
                .enemy_fighters
                .map(|place| (ENEMY_FIGHTERS, from_right(place))),
            Some((REACH, from_left(field.player) + way(field.reach))),
        ];
        let age = battle.age.saturating_sub(1);
        signs
            .into_iter()
            .flatten()
            .flat_map(|(sign, x)| self.signs.objects(sign, age, [x, TOP]))
            .collect()
    }

    /// Returns the plane that tells how the player's fleet is.
    fn labels(&self, board: &Board) -> Plane {
        const GAUGE: i32 = 0xac;
        const GAUGE_STEPS: i32 = 0x24;
        const RAID: i32 = 0xaa;
        const NO_RAID: i32 = 0xab;
        const RAID_PLACE: [i32; 2] = [3, 2];
        const ADVANTAGES: i32 = 0xd6;
        const NO_ADVANTAGE: i32 = 0xd5;
        const ADVANTAGE_TOP: i32 = 0x14;
        const ADVANTAGE_HEIGHT: i32 = 2;
        /// Lines that are cleared if there are fewer advantages.
        const ADVANTAGE_LINES: usize = 2;

        let mut plane = self.labels.plane(LABEL_PRIORITY, LABEL_BANK);
        let mut show = |label: i32, at: [i32; 2]| paint(&self.labels, &mut plane, label, 0, at);

        show(GAUGE + portion(board.gauge, GAUGE_STEPS), [0, 0]);
        for (column, vessel) in (0..).zip(&board.vessels) {
            if let Some(vessel) = vessel {
                write_vessel(&mut show, column, vessel);
            }
        }
        show(if board.is_raided { RAID } else { NO_RAID }, RAID_PLACE);

        let advantages = board.advantages.iter().map(|number| ADVANTAGES + number);
        let blank = ADVANTAGE_LINES.saturating_sub(board.advantages.len());
        let lines = advantages.chain(std::iter::repeat_n(NO_ADVANTAGE, blank));
        for (line, label) in (0..).zip(lines) {
            show(label, [0, ADVANTAGE_TOP + line * ADVANTAGE_HEIGHT]);
        }

        plane
    }

    /// Returns the buttons of the battle.
    fn lower(&self, battle: &Battle) -> Picture {
        const COMMANDS: i32 = 0;
        const MOVEMENTS: i32 = 0x1e;
        const BACK: i32 = 0x24;
        const LEAVE: i32 = 0x39;
        const NO_BACK: i32 = 0x3b;
        const LOOKS: i32 = 3;
        let board = &battle.board;
        let mut plane = self.panel.plane(PANEL_PRIORITY, PANEL_BANK);
        plane.glow = Some(glow(battle));
        let mut show = |label: i32, at: [i32; 2]| paint(&self.panel, &mut plane, label, 0, at);

        for (command, key) in (0..).zip(board.commands) {
            if let Some(key) = key {
                show(COMMANDS + command * LOOKS + look(key), [0, 0]);
            }
        }
        for (movement, key) in (0..).zip(board.movements) {
            let is_back = movement == 2;
            let first = match board.retreat {
                Some(Retreat::Leave) if is_back => LEAVE,
                _ if is_back => BACK,
                _ => MOVEMENTS + movement * LOOKS,
            };
            let label = if is_back && board.retreat == Some(Retreat::Blocked) {
                NO_BACK
            } else {
                first + key.map_or(0, look)
            };
            show(label, [0, 0]);
        }
        for (column, foe) in (0..).zip(board.foes) {
            if let Some(foe) = foe {
                write_foe(&mut show, column, foe);
            }
        }

        let mut picture = Picture {
            planes: vec![(plane, Fade::default())],
            ..Picture::default()
        };
        picture.plane_palette.load(PANEL_BANK, &self.panel.palette);
        picture
    }

    /// Returns a screen of a melee.
    fn crews(&self, battle: &Battle, layer: usize) -> Picture {
        const ORDERS: i32 = 0x29;
        const SKILLS: i32 = 0x35;
        const LOOKS: i32 = 3;
        const LOWER_ROW: i32 = 32;
        const TILE: i32 = 8;
        const SKILL: usize = 4;
        const UPPER_HAND: i32 = 0x40;
        /// Tiles of a portrait.
        const PORTRAIT_SIZE: usize = 64;

        let board = &battle.board;
        let mut plane = self.melee.plane(PANEL_PRIORITY, PANEL_BANK);
        for (order, key) in board.melee.into_iter().enumerate() {
            let Some(key) = key else {
                continue;
            };

            let first = if order == SKILL {
                SKILLS + (board.skill - 1) * LOOKS
            } else {
                ORDERS + order as i32 * LOOKS
            };
            let label = first + look(key);
            paint(&self.melee, &mut plane, label, 0, [0, LOWER_ROW]);
        }

        let mut show = |label: i32, at: [i32; 2]| paint(&self.melee, &mut plane, label, 0, at);
        for (side, crew) in board.crews.iter().enumerate() {
            write_crew(&mut show, side, crew);
        }
        show(UPPER_HAND + board.upper_hand, [0, 0]);
        if layer != UPPER {
            plane.scroll[1] = LOWER_ROW * TILE;
            plane.glow = Some(glow(battle));
        }

        // The portraits take the place of the first tiles, and of their colours.
        let mut picture = Picture::default();
        picture.plane_palette.load(PANEL_BANK, &self.melee.palette);
        for (side, portrait) in self.portraits.iter().enumerate() {
            if let Some((_, portrait)) = portrait {
                portrait.replace_tiles(&mut plane, side * PORTRAIT_SIZE);
                let bank = PANEL_BANK + side as u8;
                picture.plane_palette.load(bank, &portrait.palette);
            }
        }

        picture.planes = vec![(plane, Fade::default())];
        picture
    }
}

/// Returns how bright the buttons and what is behind them are.
fn glow(battle: &Battle) -> [i32; 2] {
    const BRIGHTEST: i32 = 31;
    const FULL: i32 = 16;

    [battle.glow, BRIGHTEST - battle.glow].map(|part| part.min(FULL))
}

/// Returns which of the three pictures of a button shows.
const fn look(key: Key) -> i32 {
    match key {
        Key::Ready => 0,
        Key::Chosen => 1,
        Key::Off => 2,
    }
}

/// Loads the labels, with the tile that the command gauge lacks at one level.
///
/// The original leaves the tile of the level before in its place.
fn load_labels(data: &GameData) -> Result<Backdrop, ViewError> {
    const LEVEL_6: usize = 178;
    const PLACE: [u16; 2] = [1, 15];
    /// The unused tile that continues the one on its left, in the same colours.
    const MISSING: u16 = 0x3139;

    let mut labels = load(data, "W000BG2")?;
    labels.add_tile(LEVEL_6, PLACE, MISSING);
    Ok(labels)
}

/// Returns how many steps of a bar are full.
fn portion([value, limit]: [i32; 2], steps: i32) -> i32 {
    let filled = value * steps;
    filled.checked_div(limit).unwrap_or(filled)
}

/// Shows how one of the crews in a melee is.
fn write_crew(show: &mut impl FnMut(i32, [i32; 2]), side: usize, crew: &Crew) {
    const COMMANDS: i32 = 0x21;
    const LEADERS: i32 = 0x64;
    const STAR: i32 = 0x43;
    const NO_STAR: i32 = 0x44;
    const STARS: i32 = 3;
    const GAUGE: i32 = 0x49;
    const GAUGE_STEPS: i32 = 20;
    const DIGITS: i32 = 1;
    /// Large digits are two tiles wide.
    const LARGE_WIDTH: i32 = 2;

    /// Where everything is for the player's crew, and for the enemy's.
    const COUNT_DIGITS: [i32; 2] = [0xc, 0x17];
    const LEFT: [i32; 2] = [3, 0x13];
    const NAME_LEFT: [i32; 2] = [4, 0x17];
    const STAR_LEFT: [i32; 2] = [1, 0x14];
    const SKILL_LEFT: [i32; 2] = [7, 0x17];
    const GAUGE_LEFT: [i32; 2] = [0, 0x1e];

    show(COMMANDS + crew.command, [LEFT[side], 13]);
    for (y, (leader, stars)) in (8..).zip(crew.leaders.into_iter().zip(crew.stars)) {
        show(LEADERS + leader, [NAME_LEFT[side], y]);
        for index in 0..STARS {
            let label = if stars > index { STAR } else { NO_STAR };
            show(label, [STAR_LEFT[side] + index, y]);
        }
    }

    let mut show_large =
        |label: i32, [x, y]: [i32; 2]| show(label, [LEFT[side] + x * LARGE_WIDTH, y]);
    number(&mut show_large, crew.count, 5, COUNT_DIGITS[side], [0, 11]);
    number(show, crew.skill, 3, DIGITS, [SKILL_LEFT[side], 15]);
    let gauge = GAUGE + portion(crew.gauge, GAUGE_STEPS);
    show(gauge, [GAUGE_LEFT[side], 13]);
}

/// Shows a ship of the enemy as a button.
fn write_foe(show: &mut impl FnMut(i32, [i32; 2]), column: i32, foe: Foe) {
    const WIDTH: i32 = 6;
    const LOOKS: i32 = 3;
    const FRAMES: i32 = 0x3f;
    const CLASSES: i32 = 0x53;
    const FORMATIONS: i32 = 0x6a;

    let at = [1 + column * WIDTH, 0];
    let look = look(foe.key);
    show(FRAMES + column * LOOKS + look, at);
    if !foe.is_hidden {
        show(CLASSES + foe.class * LOOKS + look, at);
    }
    show(FORMATIONS + foe.formation * LOOKS + look, at);
}

/// Shows how one of the player's ships is.
fn write_vessel(show: &mut impl FnMut(i32, [i32; 2]), column: i32, vessel: &Vessel) {
    const WIDTH: i32 = 6;
    const TOP: i32 = 0x13;
    const FRAMES: i32 = 0x84;
    const NO_WEAPON: i32 = 0x83;
    const WEAPONS: i32 = 0x74;
    const WEAPON_LOOKS: i32 = 3;
    const BAR_STEPS: i32 = 16;
    const CREW: i32 = 0xf0;
    const HEALTH: i32 = 0x99;
    const BLANK_PAIR: i32 = 0x6e;
    const CAPTIONS: [i32; 2] = [0x6f, 0x70];

    let left = column * WIDTH;
    show(FRAMES + column, [left + 1, TOP]);
    for (x, weapon) in (left + 2..).zip(vessel.weapons) {
        let label = match weapon {
            None => NO_WEAPON,
            Some(Weapon { kind, reaches }) => {
                let look = match reaches {
                    Some(true) => 0,
                    Some(false) => 1,
                    None => 2,
                };
                WEAPONS + kind * WEAPON_LOOKS + look
            }
        };
        show(label, [x, TOP]);
    }

    show(CREW + portion(vessel.crew, BAR_STEPS), [left + 3, TOP + 2]);
    show(
        HEALTH + portion(vessel.health, BAR_STEPS),
        [left + 3, TOP + 1],
    );
    pairs(show, vessel.health[0], 6, BLANK_PAIR, [left + 4, TOP + 3]);
    pairs(show, vessel.fighters, 2, BLANK_PAIR, [left + 6, TOP + 4]);
    show(CAPTIONS[0], [left + 3, TOP + 3]);
    show(CAPTIONS[1], [left + 4, TOP + 4]);
}
