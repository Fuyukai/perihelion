//! The dialogue scene: text, choices, portraits, and changes of cutscene.

mod font;
mod layout;
mod stage;

use std::{mem, ops::Range};

use perihelion_script::{
    Command, CutsceneFiles, Effect, Engine, Next, Operand, ScriptFault, ScriptHost, Step, TextPart,
};
use serde::{Deserialize, Serialize};

pub use font::Font;
pub use layout::{Choices, Glyph, Item, Mark};
use layout::{Layout, split};
pub use stage::{Figure, Plate, Stage};
use stage::{MARK_STEPS, Marks};

use crate::{
    Buttons, Dice, Effects, GameData, Input,
    cutscene::{CameraPose, Cue, Cutscene, Setting},
    sounds::{Reply, Sounds},
};

/// Number of the speaker while nobody speaks.
const NOBODY: i16 = -1;
/// Number of the speaker while the narrator speaks.
const NARRATOR: i16 = -2;

const NORMAL_RATE: i32 = 2;
const FAST_RATE: i32 = 10;
const PAGE_WAIT: i32 = 4;

/// Steps for which a choice lights up before it counts.
const PRESSED_STEPS: u32 = 15;

/// Passes after an advance before the text can be hidden.
const COOLDOWN: i32 = 10;

const FULL_LEVEL: i32 = 16;
/// Value of the first scene parameter at which a fade moves by one level a pass.
const FADE_BASE: i32 = 4;

/// How fast text appears.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSpeed {
    /// As in the original.
    #[default]
    Original,
    /// Three times as fast. The player can complete a page at once.
    Fast,
    /// All at once.
    Instant,
}

impl TextSpeed {
    /// Returns the steps by which a pass reveals more than the original does.
    const fn extra_steps(self) -> u32 {
        match self {
            Self::Original => 0,
            Self::Fast => 4,
            Self::Instant => u32::MAX,
        }
    }
}

/// Why the text does not go on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Hold {
    #[default]
    None,
    /// Counts down, and ends early if the player asks for it.
    Skippable,
    /// Counts down.
    Pause,
    /// Lasts until a cutscene has changed.
    Cutscene,
}

/// A portrait that dialogue has introduced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Portrait {
    /// Number of the nameplate, times 100, plus the number of the expression.
    pub number: i16,
}

/// A stage in the change from one cutscene to another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Change {
    #[default]
    None,
    FadeOut,
    Load,
    FadeIn,
}

/// One of the two layers on which cutscenes play.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    /// Files of the cutscene that is shown.
    pub shown: CutsceneFiles,
    /// Brightness, from 0 to 16.
    pub level: i32,
    /// The cutscene that plays, once there is one.
    pub scene: Option<Cutscene>,
    /// Whether the cutscene that is shown has yet to be loaded.
    is_due: bool,
    next: Option<CutsceneFiles>,
    change: Change,
    delay: i32,
}

/// A screen shake.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shake {
    /// How far it moves the picture.
    pub strength: i32,
    /// Frames that remain.
    pub frames: i32,
}

impl Shake {
    /// Returns how far it moves the portrait to the left and up, and the cutscene to the left.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "the original calculates with small floating-point numbers"
    )]
    fn displacement(self, clock: u32) -> [i32; 3] {
        const SPEEDS: [f32; 3] = [2.0, 2.1, 3.5];
        const SCALE: f32 = 1.0e-5;
        /// The sine of every sixteenth of a turn, with 4096 for 1.
        const SINES: [i32; 16] = [
            0, 1567, 2896, 3784, 4096, 3784, 2896, 1567, 0, -1567, -2896, -3784, -4096, -3784,
            -2896, -1567,
        ];

        SPEEDS.map(|speed| {
            let turn = (clock as f32 * speed) as u32 as usize % SINES.len();
            ((self.frames * SINES[turn] * self.strength) as f32 * SCALE) as i32
        })
    }
}

/// The state of the dialogue scene.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dialogue {
    /// Elements of the current page.
    pub items: Vec<Item>,
    /// Elements of the current page that did not fit on the screen, and are shown next.
    rest: Vec<Item>,
    /// Portraits that can appear, by slot.
    pub portraits: [Option<Portrait>; 2],
    /// Number of the current speaker, on the same scale as portraits.
    pub speaker: i16,
    /// Cutscene layers.
    pub layers: [Layer; 2],
    /// Where the camera is. Both layers move the same one.
    pub camera: CameraPose,
    /// Effects in the cutscene of the lower layer.
    pub effects: Effects,
    /// Screen shake.
    pub shake: Shake,
    /// Whether the dialogue window shows.
    pub window: bool,
    /// Whether the player has hidden the dialogue.
    pub hidden: bool,
    /// What the lower screen shows.
    pub stage: Stage,
    layout: Layout,
    /// Where the next page starts in the current segment.
    /// Bytes of the segment that the current page takes up.
    page: Range<usize>,
    rate: i32,
    /// How fast this page appears, apart from the rate.
    text_speed: TextSpeed,
    /// Whether the player wants the rest of the page at once.
    hurried: bool,
    wait: i32,
    hold: Hold,
    hold_steps: i32,
    held: bool,
    advance: bool,
    /// A page has ended, and the next one needs the player.
    page_ended: bool,
    needs_player: bool,
    /// Whether the end of the page invites the player to continue.
    prompt: bool,
    selecting: bool,
    selected: Option<i32>,
    /// The choice that lights up before it counts, and the age of its look.
    pressed: Option<(i32, u32)>,
    /// Whether that choice has already been heard.
    has_answered: bool,
    /// The choice made in the current segment, once the page has gone.
    pub(crate) picked: Option<i32>,
    cooldown: i32,
    skip: bool,
    /// A broken code keeps the rest of the page's codes from acting.
    jammed: bool,
}

impl Default for Dialogue {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            rest: Vec::new(),
            portraits: [None; 2],
            speaker: 0,
            layers: [Layer::default(), Layer::default()],
            camera: CameraPose::default(),
            effects: Effects::default(),
            shake: Shake::default(),
            window: true,
            hidden: false,
            stage: Stage::default(),
            layout: Layout::default(),
            page: 0..0,
            rate: NORMAL_RATE,
            text_speed: TextSpeed::Original,
            hurried: false,
            wait: 0,
            hold: Hold::None,
            hold_steps: 0,
            held: false,
            advance: false,
            page_ended: false,
            needs_player: false,
            prompt: false,
            selecting: false,
            selected: None,
            pressed: None,
            has_answered: false,
            picked: None,
            cooldown: COOLDOWN,
            skip: false,
            jammed: false,
        }
    }
}

impl Dialogue {
    /// Returns the choices that the page offers.
    pub const fn choices(&self) -> &Choices {
        &self.layout.choices
    }

    /// Returns which bytes of the segment's source the current page takes up.
    pub const fn page(&self) -> &Range<usize> {
        &self.page
    }

    /// Tells whether the page is complete and waits for the player.
    pub fn is_waiting(&self) -> bool {
        let undecided = self.selecting && self.selected.is_none() && self.pressed.is_none();
        self.is_revealed() && (undecided || self.prompt && !self.advance)
    }

    /// Describes the state in the words of the comparison with the original.
    pub fn trace(&self) -> String {
        let action = match self.hold {
            Hold::None => 0,
            Hold::Skippable => 1,
            Hold::Pause => 2,
            Hold::Cutscene => 8,
        };
        let layers = self.layers.each_ref().map(|layer| {
            let camera = layer.next.and_then(|next| next.camera).unwrap_or(-1);
            format!("{}:{}:{camera}", layer.change as i32, layer.level)
        });
        let items = self.items.iter().map(|item| match &item.mark {
            Mark::Text(glyph) => glyph.trace(1, item.delay),
            Mark::Choice(glyph) => glyph.trace(2, item.delay),
            Mark::Code(_) => format!("c:{}:{}", item.delay, i32::from(item.fired)),
        });

        format!(
            "{} wait={} rate={} hold={} action={action} advance={} speaker={} gate={} lanes={} | {}",
            self.page.end,
            self.wait,
            self.rate,
            self.hold_steps,
            i32::from(self.advance),
            self.speaker,
            i32::from(self.held),
            layers.join(" "),
            items.collect::<Vec<_>>().join(" "),
        )
    }

    /// Finishes the current segment at once, and picks one of its choices if it has any.
    pub fn finish_segment<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        font: &Font,
        ship_name: &[u8],
        reply: Option<i32>,
    ) -> Result<Step, ScriptFault> {
        self.pressed = None;
        self.has_answered = false;

        loop {
            self.finish_page(engine)?;
            if self.selecting {
                self.selected = reply;
            }

            self.advance = true;
            if let Some(step) = self.turn_page(engine, font, ship_name)?.1 {
                self.finish_page(engine)?;
                self.picked = None;
                return Ok(step);
            }
        }
    }

    /// Reveals the whole page at once, and completes changes of cutscene.
    fn finish_page<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
    ) -> Result<(), ScriptFault> {
        for index in 0..self.items.len() {
            let item = &mut self.items[index];
            item.delay = 0;

            if let Mark::Code(Some(part)) = &item.mark
                && !mem::replace(&mut item.fired, true)
            {
                let part = part.clone();
                self.act(engine, &part)?;
            }
        }

        for layer in &mut self.layers {
            layer.finish();
        }

        self.wait = 0;
        self.held = false;
        self.hold = Hold::None;
        self.hold_steps = 0;
        self.shake = Shake::default();
        self.stage.write(&self.items);
        self.present(engine)?;
        self.stage.settle();

        Ok(())
    }

    /// Tells whether there is something to see, so that the scene can appear.
    pub const fn is_ready(&self) -> bool {
        self.layers[1].shown.camera.is_some()
    }

    /// Lets the marks of the window move on while the scene disappears.
    pub fn disappear(&mut self) {
        self.stage.age_marks();
    }

    /// Prepares the window and the marks for the state in which a pass finds the scene.
    pub fn prepare(&mut self) {
        self.stage.mark(&Marks {
            hidden: self.hidden,
            window: self.window,
            prompt: self.prompt && self.is_revealed(),
            boxes: self.layout.choices.count,
            pressed: self.pressed,
        });
        self.pressed = self.pressed.and_then(|(row, age)| {
            let age = age + MARK_STEPS;
            if age <= PRESSED_STEPS {
                return Some((row, age));
            }

            self.selected = Some(row);
            self.has_answered = true;
            None
        });

        if self.hidden {
            self.stage.glyphs.clear();
        }
    }

    /// Updates the portrait and the nameplate after the text has moved on.
    pub fn present<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
    ) -> Result<(), ScriptFault> {
        const PLATE_STYLE: Operand = Operand::Variable(275);
        const FADE_COLOUR: Operand = Operand::Variable(1596);

        let style = engine.read(PLATE_STYLE)?;
        self.stage
            .follow(self.speaker, &self.portraits, self.hidden, style);
        self.stage.fades_to_white = engine.read(FADE_COLOUR)? != 0;

        Ok(())
    }

    /// Moves the screen shake on.
    pub fn quake(&mut self, clock: u32) {
        let [x, y, scene] = self.shake.displacement(clock);
        self.stage.figure_shift = [x, y];
        self.stage.scene_shift = scene;
        self.shake.frames = (self.shake.frames - 1).max(0);
    }

    fn is_revealed(&self) -> bool {
        let Some(last) = self.items.last() else {
            return true;
        };

        last.delay == 0 && !self.held && self.wait == 0
    }

    /// Reacts to the player. This happens on every pass of the scene.
    pub(crate) fn listen(&mut self, input: Input, sounds: &mut Sounds) {
        const SKIP: Buttons = Buttons::L.with(Buttons::R);

        let skip = input.held.any(SKIP);
        let start = input.pressed.any(Buttons::START);
        let revealed = self.is_revealed();
        self.cooldown = (self.cooldown - 1).max(0);
        self.skip = skip;
        self.text_speed = input.text_speed;

        if self.hidden {
            if start {
                self.hidden = false;
                self.stage.resume = None;
            }
            return;
        }

        if self.pressed.is_some() {
            return;
        }

        let can_hide = self.window && revealed && self.prompt || self.layout.choices.count != 0;
        if start && self.cooldown == 0 && can_hide {
            self.hidden = true;
        }

        let touched = input
            .tap
            .is_some_and(|[_, y]| !self.window || (129..192).contains(&y));
        let accepts = touched || input.pressed.any(Buttons::A) || skip;

        if accepts && self.hold == Hold::Skippable {
            self.hold = Hold::None;
            self.hold_steps = 0;
        }

        if accepts && !revealed && input.text_speed != TextSpeed::Original {
            self.hurried = true;
        }

        if accepts && revealed {
            self.advance = true;
            self.cooldown = COOLDOWN;
            self.rate = if skip { FAST_RATE } else { NORMAL_RATE };
        }

        if let Some(touch) = input.tap.filter(|_| revealed)
            && let Some(row) = self.choice_at(touch)
        {
            if input.lights_buttons {
                sounds.reply(Reply::Choose);
                self.pressed = Some((row, 0));
            } else {
                self.selected = Some(row);
            }
            self.cooldown = COOLDOWN;
        }
    }

    /// Finds the choice at a position on the lower screen.
    fn choice_at(&self, [x, y]: [i32; 2]) -> Option<i32> {
        const FIRST_ROW: i32 = 68;
        const ROW_SPACING: i32 = 32;
        const ROW_HEIGHT: i32 = 28;

        let count = self.layout.choices.count;
        let first = FIRST_ROW - count * 16;

        (0..count.min(4)).find(|row| {
            let top = first + row * ROW_SPACING;
            (33..224).contains(&x) && (top + 1..top + ROW_HEIGHT).contains(&y)
        })
    }

    /// Moves the text on. This happens on every second pass of the scene.
    ///
    /// Returns the segments that ended, of which the last may leave the scene.
    pub fn read<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        font: &Font,
        ship_name: &[u8],
    ) -> Result<Vec<Step>, ScriptFault> {
        let mut steps = Vec::new();

        loop {
            let again = self.turn(engine, font, ship_name, &mut steps)?;
            self.reveal(engine)?;
            self.stage.write(&self.items);

            let left = steps
                .last()
                .is_some_and(|step| !matches!(step.next, Next::Segment(_)));
            if left || !again {
                return Ok(steps);
            }
        }
    }

    /// Goes to the next page if it is time, and returns whether that page has no text.
    fn turn<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        font: &Font,
        ship_name: &[u8],
        steps: &mut Vec<Step>,
    ) -> Result<bool, ScriptFault> {
        loop {
            let (empty, step) = self.turn_page(engine, font, ship_name)?;
            let Some(step) = step else {
                return Ok(empty);
            };

            steps.push(step);
            if !matches!(step.next, Next::Segment(_)) {
                return Ok(false);
            }
            if steps.len() >= ScriptFault::LONGEST_RUN {
                return Err(ScriptFault::Endless(engine.state.segment));
            }
        }
    }

    /// Goes to the next page, or to the next segment if this was the last one.
    ///
    /// Also returns whether there is a new page, and it has no text.
    fn turn_page<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        font: &Font,
        ship_name: &[u8],
    ) -> Result<(bool, Option<Step>), ScriptFault> {
        if !self.may_turn(engine)? {
            return Ok((false, None));
        }

        if !self.rest.is_empty() {
            (self.items, self.rest) = split(mem::take(&mut self.rest));
            self.hurried = false;
            return Ok((false, None));
        }

        let id = engine.state.segment;
        let segment = engine
            .script
            .segments()
            .get(id)
            .ok_or(ScriptFault::MissingSegment(id))?;
        let rest = &engine.script.source(segment)[self.page.end..];

        if rest.is_empty() {
            self.page = 0..0;
            return Ok((false, Some(engine.choose_next()?)));
        }

        let page = &rest[..page_end(rest)];
        self.page = self.page.end..self.page.end + page.len();
        self.items = self.layout.arrange(engine, font, ship_name, page)?;
        if self.layout.choices.count == 0 {
            // The original loses what does not fit, and writes past its list of sprites.
            (self.items, self.rest) = split(mem::take(&mut self.items));
        }
        self.jammed = false;
        self.hurried = false;
        if let Some(shown) = self.layout.window.take() {
            self.window = shown == 1;
        }

        let empty = self
            .items
            .iter()
            .all(|item| matches!(item.mark, Mark::Code(_)));
        Ok((empty, None))
    }

    /// Decides whether the current page is over.
    fn may_turn<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
    ) -> Result<bool, ScriptFault> {
        if !self.is_revealed() {
            self.wait = (self.wait - 1).max(0);
            return Ok(false);
        }

        self.needs_player |= mem::take(&mut self.page_ended);

        if self.selecting {
            let Some(selected) = self.selected else {
                return Ok(false);
            };

            if !mem::take(&mut self.has_answered) {
                engine.perform(Effect::PlaySoundEffect(Reply::Choose as i32));
            }
            if let Some(result) = self.layout.choices.result {
                engine.write(result, selected)?;
            }
            self.picked = Some(selected);
            self.selecting = false;
            self.layout.choices.count = 0;
        } else if self.needs_player && !self.advance {
            return Ok(false);
        }

        // The original also answers a player who continues what goes on by itself.
        if self.needs_player && self.advance && !self.skip {
            engine.perform(Effect::PlaySoundEffect(Reply::Press as i32));
        }

        self.prompt = false;
        self.held = false;
        self.advance = false;
        self.needs_player = false;

        Ok(true)
    }

    /// Reveals more of the page, and carries out the codes that this reaches.
    fn reveal<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
    ) -> Result<(), ScriptFault> {
        // Reaching the end of a page can lower the rate.
        let mut step = 0;
        while step < self.rate {
            self.reveal_step(engine)?;
            step += 1;
        }

        self.hasten(engine)
    }

    /// Reveals more than the original would, up to the next pause or change of cutscene.
    ///
    /// Pages that turn by themselves keep their time, which is all there is to read them.
    fn hasten<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
    ) -> Result<(), ScriptFault> {
        let stays = self.items.iter().any(|item| {
            matches!(
                item.mark,
                Mark::Code(Some(TextPart::PageEnd | TextPart::ChoiceEnd))
            )
        });
        let steps = if self.hurried {
            u32::MAX
        } else {
            self.text_speed.extra_steps()
        };
        if !stays || steps == 0 {
            return Ok(());
        }

        for _ in 0..steps {
            let is_complete = self.items.iter().all(|item| item.delay == 0);
            if is_complete || self.held || self.hold_steps != 0 {
                break;
            }
            self.reveal_step(engine)?;
        }

        Ok(())
    }

    /// Reveals the page by one step, and carries out the codes that this reaches.
    fn reveal_step<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
    ) -> Result<(), ScriptFault> {
        self.held = self.hold_steps != 0;
        if self.held && self.hold != Hold::Cutscene {
            self.hold_steps -= 1;
        }

        for index in 0..self.items.len() {
            let item = &mut self.items[index];

            if item.delay < 3
                && !item.fired
                && !self.held
                && let Mark::Code(part) = &item.mark
            {
                item.fired = true;
                if let Some(part) = part.clone() {
                    self.act(engine, &part)?;
                }
            }

            let item = &mut self.items[index];
            if item.delay == 1 || !self.held {
                item.delay = (item.delay - 1).max(0);
            }
        }

        Ok(())
    }

    /// Carries out a code that the reveal has reached.
    fn act<Host: ScriptHost>(
        &mut self,
        engine: &mut Engine<'_, Host>,
        part: &TextPart,
    ) -> Result<(), ScriptFault> {
        if self.jammed {
            return Ok(());
        }

        let number = |engine: &Engine<'_, Host>, id: i32| {
            let character = engine.script.labels().character(id);
            character.map_or(0, |character| character.number().cast_signed())
        };

        match part {
            TextPart::Portrait { slot, character } => {
                let number = number(engine, *character);
                self.portraits[usize::from(*slot != 0)] = Some(Portrait { number });
                self.speaker = number;
            }
            TextPart::Speaker(character) => self.speaker = number(engine, *character),
            TextPart::HidePortrait(character) => {
                let number = number(engine, *character);
                let hidden = self
                    .portraits
                    .iter_mut()
                    .find(|portrait| portrait.is_some_and(|portrait| portrait.number == number));

                if let Some(hidden) = hidden {
                    *hidden = None;
                    if self.speaker == number {
                        self.speaker = NOBODY;
                    }
                }
            }
            TextPart::HidePortraits => {
                self.portraits = [None; 2];
                self.speaker = NOBODY;
            }
            TextPart::ClearSpeaker => self.speaker = NOBODY,
            TextPart::Narrator => self.speaker = NARRATOR,
            TextPart::Broken => self.jammed = true,
            TextPart::Pause { steps, skippable } => {
                let steps = engine.read(*steps)?;
                let hold = if *skippable {
                    Hold::Skippable
                } else {
                    Hold::Pause
                };
                self.hold_for(hold, steps);
            }
            TextPart::Cutscene { layer, id, wait } => {
                let files = engine.script.labels().cutscene_files(*id);
                self.layers[*layer].request(files.unwrap_or_default());
                if *wait {
                    self.hold_for(Hold::Cutscene, 1);
                }
            }
            TextPart::Pictures(files) => {
                let mut numbers = [0; 3];
                for (number, file) in numbers.iter_mut().zip(files) {
                    *number = engine.read(*file)?;
                }
                self.layers[0].request(numbers.into());
                self.hold_for(Hold::Cutscene, 1);
            }
            TextPart::ShipPicture => {
                let picture = ship_picture(engine)?;
                self.layers[0].request([picture; 3].into());
                self.hold_for(Hold::Cutscene, 1);
            }
            TextPart::Shake(strength) => {
                self.shake = Shake {
                    strength: engine.read(*strength)?,
                    frames: 32,
                };
            }
            TextPart::PageEnd => {
                self.page_ended = true;
                self.prompt = true;
                self.wait = PAGE_WAIT;
                self.rate = NORMAL_RATE;
            }
            TextPart::ChunkEnd => {
                self.prompt = false;
                self.wait = PAGE_WAIT;
                self.rate = NORMAL_RATE;
            }
            TextPart::ChoiceEnd => {
                self.selecting = true;
                self.page_ended = true;
                self.prompt = false;
                self.wait = PAGE_WAIT;
                self.rate = NORMAL_RATE;
            }
            TextPart::ChoiceStart { .. } => self.selected = None,
            TextPart::NewLine => self.prompt = false,
            TextPart::SoundEffect(id) => engine.perform(Effect::PlaySoundEffect(*id)),
            TextPart::StopSoundEffect { id, fade } => engine.perform(Effect::StopSoundEffect {
                id: *id,
                fade: *fade,
            }),
            TextPart::RecordedMusic { ends, recording } => {
                let recording = engine.read(*recording)?;
                match engine.read(*ends)? {
                    0 => engine.perform(Effect::PlayRecordedMusic(Some(recording))),
                    1 => engine.perform(Effect::PlayRecordedMusic(None)),
                    _ => {}
                }
            }
            // Here, the script decides how slowly the music fades away.
            TextPart::Command(Command::StopMusic { fade: 1.. }) => {
                let fade = engine.state.parameters[1].into();
                engine.perform(Effect::StopMusic { fade });
            }
            TextPart::Command(command) if acts_late(command) => engine.run(command)?,
            _ => {}
        }

        Ok(())
    }

    const fn hold_for(&mut self, hold: Hold, steps: i32) {
        self.hold = hold;
        self.hold_steps = steps;
        self.held = true;
    }

    /// Moves a change of cutscene on. This happens on every second pass for each layer.
    ///
    /// `speed` is the first of the scene parameters.
    pub fn change(&mut self, layer: usize, speed: i16) {
        if self.layers[layer].change(i32::from(speed) - FADE_BASE) {
            self.hold = Hold::None;
        }
    }
}

impl Dialogue {
    /// Moves the cutscene of a layer on by one step.
    ///
    /// The effects of both layers move with the upper one. If `repeats` is set, the cutscene of
    /// the lower one starts again at its end. Returns what is to be heard.
    pub(crate) fn play(
        &mut self,
        data: &GameData,
        dice: &mut Dice,
        layer: usize,
        repeats: bool,
    ) -> Option<Cue> {
        let cue = self.play_scene(data, dice, layer, repeats && layer == 0);

        if let Some(lower) = self.layers[0].scene.as_ref().filter(|_| layer == 0) {
            let depths = lower.actors.iter().map(|actor| actor.position[2]);
            self.effects.follow(depths);
        }
        if layer == 1 {
            self.effects.step(&data.effects, dice);
        }

        cue
    }

    fn play_scene(
        &mut self,
        data: &GameData,
        dice: &mut Dice,
        layer: usize,
        repeats: bool,
    ) -> Option<Cue> {
        let scene = self.layers[layer].scene.as_mut()?;
        let mut cue = scene.play(&mut self.camera, repeats);
        if let Some(Cue::Burst(burst)) = cue {
            self.effects.start(&data.effects, burst, dice);
            cue = None;
        }

        // The original always moves the models of the lower layer, whichever one it draws.
        let moving: Vec<_> = scene.actors.iter().map(|actor| actor.moves).collect();
        if let Some(lower) = &mut self.layers[0].scene {
            for (actor, _) in lower
                .actors
                .iter_mut()
                .zip(moving)
                .filter(|(_, moves)| *moves)
            {
                actor.age += 1;
            }
        }

        cue
    }

    /// Loads the cutscenes that the layers have changed to.
    pub(crate) fn load(&mut self, data: &GameData, setting: &Setting) {
        for (index, layer) in self.layers.iter_mut().enumerate() {
            if !mem::take(&mut layer.is_due) {
                continue;
            }

            layer.scene = Some(Cutscene::load(data, layer.shown, setting));
            self.effects.clear();
            if index == 0 {
                self.effects.follow(std::iter::empty());
            }
        }
    }
}

impl Layer {
    /// Returns how far the layer has faded, in sixteenths.
    pub const fn darkness(&self) -> i32 {
        FULL_LEVEL - self.level
    }

    /// Tells whether the layer has its full brightness.
    pub const fn is_steady(&self) -> bool {
        self.level == FULL_LEVEL
    }

    /// Asks for another cutscene, unless it has no camera, which cancels the request.
    fn request(&mut self, files: CutsceneFiles) {
        self.next = files.camera.is_some().then_some(files);
        self.change = Change::FadeOut;
    }

    /// Completes a change at once.
    fn finish(&mut self) {
        let Some(next) = self.next.take() else {
            return;
        };

        if matches!(self.change, Change::FadeOut | Change::Load) {
            self.shown = next;
            self.is_due = true;
        }
        self.change = Change::None;
        self.level = FULL_LEVEL;
    }

    /// Returns whether the change is complete.
    fn change(&mut self, slowness: i32) -> bool {
        let Some(next) = self.next else {
            return false;
        };

        match self.change {
            Change::None => {
                self.next = None;
                self.delay = 0;
            }
            Change::FadeOut if self.shown.camera.is_none() => {
                self.level = 0;
                self.change = Change::Load;
            }
            Change::FadeOut => {
                self.fade(-1, slowness);
                if self.level == 0 {
                    self.change = Change::Load;
                }
            }
            Change::Load => {
                self.shown = next;
                self.is_due = true;
                self.change = Change::FadeIn;
            }
            Change::FadeIn => {
                self.fade(1, slowness);
                if self.level == FULL_LEVEL {
                    self.change = Change::None;
                    return true;
                }
            }
        }

        false
    }

    /// Changes the brightness by one step, or by several if the slowness is negative.
    fn fade(&mut self, direction: i32, slowness: i32) {
        if self.delay < slowness {
            self.delay += 1;
            return;
        }

        self.delay = 0;
        self.level = (self.level + direction * (-slowness).max(1)).clamp(0, FULL_LEVEL);
    }
}

/// Finds where a page ends: after its first `\r` or `\z`, or with the segment.
fn page_end(source: &[u8]) -> usize {
    let mut from = 0;

    while let Some(start) = source[from..]
        .windows(2)
        .position(|window| window == b"[\\")
    {
        from += start + 2;
        let name = &source[from..source.len().min(from + 4)];
        let ends = name
            .windows(2)
            .any(|window| window == b"r]" || window == b"z]");

        if ends && let Some(end) = source[from..].iter().position(|byte| *byte == b']') {
            return from + end + 1;
        }
    }

    source.len()
}

/// Finds the picture that belongs to a module of the player's ship.
fn ship_picture<Host: ScriptHost>(engine: &mut Engine<'_, Host>) -> Result<i32, ScriptFault> {
    const MODULE: Operand = Operand::Variable(401);
    const PICTURE: Operand = Operand::Variable(771);
    const FIRST_PICTURE: i32 = 0x701d;

    let module = engine.read(MODULE)?;
    let module = engine
        .host
        .table_cell(perihelion_script::Table::Party, 0, module);
    let picture = engine.read(PICTURE)?;
    let picture = engine
        .host
        .table_cell(perihelion_script::Table::Module, module.into(), picture);

    Ok(i32::from(picture) + FIRST_PICTURE)
}

/// Tells whether a command runs when the reveal reaches it.
const fn acts_late(command: &Command) -> bool {
    matches!(
        command,
        Command::SetParameter { .. }
            | Command::PlayMusic(_)
            | Command::PlayMusicFrom(_)
            | Command::StopMusic { .. }
            | Command::PlayRecording(_)
            | Command::StopRecording
    )
}
