use perihelion_game::{
    Battle, BattleEvent, Board, Foe, Game, GameData, Key, Melee, Retreat, Vessel, Weapon,
};
use perihelion_graphics::{
    Backdrop, Command, Fade, Frame, Object, Picture, Plane, SpaceFrame, SpacePixel, SpriteSheet,
};

use crate::{
    ViewError,
    battlefield::BattleCast,
    glints::GlintView,
    monitor::Monitor,
    panel::{paint, pairs},
    props::parse,
    sky::UPPER,
    stage::load,
};

const LABEL_PRIORITY: u8 = 0;
const PANEL_PRIORITY: u8 = 1;
const LABEL_BANK: u8 = 8;
const PANEL_BANK: u8 = 0;

/// Draws a battle.
///
/// Melees only have their buttons so far.
#[derive(Debug)]
pub struct BattleView {
    panel: Backdrop,
    labels: Backdrop,
    melee: Backdrop,
    signs: SpriteSheet,
    glints: GlintView,
    monitor: Monitor,
    cast: Option<Box<BattleCast>>,
    /// Whether the battlefield is out of sight.
    is_melee: bool,
}

impl BattleView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        let signs = "/data/Cg/Obd/W000OBJ.obd".to_owned();

        Ok(Self {
            panel: load(data, "W000BG1")?,
            labels: load(data, "W000BG2")?,
            melee: load(data, "W001BG1")?,
            signs: parse(data, signs, SpriteSheet::parse)?,
            glints: GlintView::new(data)?,
            monitor: Monitor::default(),
            cast: None,
            is_melee: false,
        })
    }

    /// Prepares a screen for drawing, and returns what is not in three dimensions.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        battle: &Battle,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        /// How many pictures the monitor in the cockpit is behind.
        const DELAY: usize = 1;

        let commands = self.commands(data, game, battle, layer)?;
        self.is_melee = is_melee(battle);
        if let Some(cast) = &mut self.cast {
            cast.prepare(&commands, game.world.clock, layer);
            if layer != UPPER {
                cast.show_monitor(self.monitor.outside(DELAY));
            }
        }

        Ok(self.picture(battle, layer))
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
        if is_melee(battle) {
            return Ok(vec![Command::Swap]);
        }

        let mut cast = match self.cast.take() {
            Some(cast) if cast.is_for(world.area, field) => cast,
            _ => Box::new(BattleCast::load(data, world.area, field)?),
        };
        cast.refit(data, field)?;

        let mut commands = cast.commands(world, field, layer);
        commands.push(Command::Swap);
        self.cast = Some(cast);
        Ok(commands)
    }

    /// Keeps a screen, on which later ones depend.
    pub fn watch(&mut self, frame: &Frame, battle: &Battle, layer: usize) {
        if layer == UPPER {
            self.glints.watch(frame, layer);
            self.monitor.watch(frame, battle.battlefield.pictures);
        }
    }

    /// Returns what a screen shows apart from the scene in three dimensions.
    fn picture(&self, battle: &Battle, layer: usize) -> Picture {
        if is_melee(battle) {
            return self.crews(&battle.board, layer);
        }

        if layer == UPPER {
            self.upper(battle)
        } else {
            self.lower(battle)
        }
    }

    /// Draws a screen as it was prepared last. A melee is only darkness so far.
    pub fn draw(&self, layer: usize) -> SpaceFrame {
        const PIXELS: usize = 256 * 192;
        const DARKNESS: SpacePixel = SpacePixel {
            colour: [0; 3],
            alpha: 31,
        };

        match &self.cast {
            Some(cast) if !self.is_melee => cast.draw(layer),
            _ => vec![DARKNESS; PIXELS],
        }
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
                picture.objects = self.field(battle);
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
        plane.window = Some([24..239, 16..55]);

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
        const BRIGHTEST: i32 = 31;
        const FULL: i32 = 16;

        let board = &battle.board;
        let mut plane = self.panel.plane(PANEL_PRIORITY, PANEL_BANK);
        plane.glow = Some([battle.glow, BRIGHTEST - battle.glow].map(|part| part.min(FULL)));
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
    fn crews(&self, board: &Board, layer: usize) -> Picture {
        const ORDERS: i32 = 0x29;
        const SKILLS: i32 = 0x35;
        const LOOKS: i32 = 3;
        const LOWER_ROW: i32 = 32;
        const TILE: i32 = 8;
        const SKILL: usize = 4;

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
        if layer != UPPER {
            plane.scroll[1] = LOWER_ROW * TILE;
        }

        let mut picture = Picture {
            planes: vec![(plane, Fade::default())],
            ..Picture::default()
        };
        picture.plane_palette.load(PANEL_BANK, &self.melee.palette);
        picture
    }
}

/// Tells whether the melee is all that shows.
const fn is_melee(battle: &Battle) -> bool {
    matches!(battle.melee, Melee::Fighting | Melee::Ending)
}

/// Returns which of the three pictures of a button shows.
const fn look(key: Key) -> i32 {
    match key {
        Key::Ready => 0,
        Key::Chosen => 1,
        Key::Off => 2,
    }
}

/// Returns how many steps of a bar are full.
fn portion([value, limit]: [i32; 2], steps: i32) -> i32 {
    let filled = value * steps;
    filled.checked_div(limit).unwrap_or(filled)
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
