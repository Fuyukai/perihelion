use std::{
    collections::VecDeque,
    error::Error,
    io::Write,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use eframe::{
    CreationContext,
    egui::{
        self, Align2, Button, CentralPanel, Checkbox, Color32, FontData, FontDefinitions,
        InputState, Key, Label, MouseWheelUnit, Panel, PointerButton, Popup, PopupCloseBehavior,
        Pos2, Rect, Slider, Ui,
        containers::menu::{MenuButton, MenuConfig},
    },
};
use perihelion_debugger::{Cheats, Gift, Playback, Request, Session, view::Options};
use perihelion_game::{Buttons, GameData, Input, TextSpeed, Typed};
use perihelion_graphics::Share;
use perihelion_script::Scene;
use perihelion_sound::Request as SoundRequest;
use perihelion_view::{GameView, Renderer};
use web_time::Instant;

use crate::{
    Antialiasing, Audio, Keeper, Layout, Settings,
    camera::Camera,
    display::Display,
    flight::Flight,
    layout::{SCREEN, arrange, fit_window},
    meter::Meter,
    notice::Notice,
    password::Password,
    shelf::{QUICK, Shelf, Wish},
    strain::Strain,
    times::{Part, Times},
};

/// Frames that the DS shows in a second.
const FRAME_RATE: f64 = 59.8261;
/// Frames to catch up on at once. When more are due, the game slows down instead.
const MOST_FRAMES: usize = 4;
/// Screens, which take turns to be drawn.
const SCREENS: u32 = 2;
/// The longest that turbo works for one picture before the last steps, which are shown.
const TURBO_BUDGET: Duration = Duration::from_millis(8);
/// The speeds of turbo to choose from.
const TURBO_SPEEDS: [u32; 3] = [2, 4, 8];
/// The key that makes the game fast while it is held.
const TURBO_KEY: Key = Key::Space;
/// The key that makes the game fast until it is pressed again.
const TURBO_TOGGLE_KEY: Key = Key::Backtick;
/// The share of a step that is over when the next one begins.
const WHOLE: Share = 4096;

/// Keys, and the buttons they stand for.
const KEYS: [(Key, Buttons); 11] = [
    (Key::Z, Buttons::A),
    (Key::A, Buttons::Y),
    (Key::B, Buttons::B),
    (Key::Enter, Buttons::START),
    (Key::Q, Buttons::L),
    (Key::W, Buttons::R),
    (Key::X, Buttons::R),
    (Key::ArrowUp, Buttons::UP),
    (Key::ArrowDown, Buttons::DOWN),
    (Key::ArrowLeft, Buttons::LEFT),
    (Key::ArrowRight, Buttons::RIGHT),
];
/// How long the slider for the volume is, in points. Its label is shorter than that.
///
/// With it, a window of the first size has room for all controls in one row.
const VOLUME_WIDTH: f32 = 50.0;
/// What the keys do, for the player.
const KEY_HELP: &str = "Z: A\nB: B\nEnter: Start\nQ: L\nW or X: R\nArrows: Up, Down, Left, Right\nF2: Saves a screenshot\nF4: Saves the quick state\nF9: Loads the quick state\nSpace: Turbo, while held\n`: Turns turbo on or off\nWheel: scrolls, or moves the view\nA ship's name can be typed";
/// The key that saves a picture of the screens.
const PHOTO_KEY: Key = Key::F2;
/// Keys for the quick save state, far enough from each other.
const STATE_KEYS: [(Key, Wish); 2] = [(Key::F4, Wish::Save(QUICK)), (Key::F9, Wish::Load(QUICK))];
/// Frames that a touch lasts at least, so that both screens have had their turn.
const TOUCH_FRAMES: u32 = 2;

const LOWER: usize = 0;
const UPPER: usize = 1;

/// What a window needs.
pub struct Setup {
    /// The running game.
    pub session: Arc<Mutex<Session>>,
    /// The data of the game.
    pub data: Arc<GameData>,
    /// What the player prefers.
    pub settings: Settings,
    /// Files with the save states, of which those that do not exist are empty.
    pub states: Vec<Vec<u8>>,
    /// Where all of that is kept.
    pub keeper: Box<dyn Keeper>,
    /// The sound output, or why there is none.
    pub audio: Result<Audio, String>,
    /// Where to write how long the work for each picture takes, if anywhere.
    pub times: Option<Box<dyn Write>>,
}

/// The window in which the game is played.
pub struct Window {
    session: Arc<Mutex<Session>>,
    data: Arc<GameData>,
    view: Box<GameView>,
    display: Display,
    camera: Camera,
    meter: Meter,
    strain: Strain,
    times: Times,
    shelf: Shelf,
    /// What the player wants to do with a save state, before the next frame.
    wish: Option<Wish>,
    notice: Notice,
    /// Whether the player was told why there is no sound, if there is none.
    has_started: bool,
    flight: Flight,
    password: Password,
    /// Whether the player has found the cheats.
    has_cheats: bool,
    /// The scene that the flown cameras are in.
    scene: Scene,
    /// Times at which the last steps of the screens were due.
    stepped: [f64; 2],
    /// Seconds between the last two steps of a screen that were shown.
    step: f64,
    /// Whether there were others between them, which were not shown.
    skips_steps: bool,
    /// Whether the game stays fast, and whether it is only while a key is held.
    is_turbo: bool,
    holds_turbo: bool,
    /// Whether the screens already show the end of their last steps.
    is_settled: bool,
    options: Options,
    /// Revision of the session that the options belong to.
    revision: Option<u64>,
    /// Time at which the next frame is due.
    due: f64,
    /// Input that no frame has seen yet.
    input: Input,
    /// The part of a row that the wheel was turned by, and that has not moved anything yet.
    turned: f32,
    /// Keys of a name that no frame has seen yet, since each one takes a single key.
    typed: VecDeque<Typed>,
    /// Frames for which a touch still lasts, even if it ends sooner.
    touch_frames: u32,
    problem: Option<String>,
    settings: Settings,
    /// The layout that the window has its size for, and whether that has a gap.
    fitted: (Layout, bool),
    /// How large a pixel of the original was in that layout, in points.
    scale: f32,
    keeper: Box<dyn Keeper>,
    /// Why the last save could not be kept.
    card_problem: Option<String>,
    /// Why the settings could not be kept.
    settings_problem: Option<String>,
    /// The sound output, or why there is none.
    audio: Result<Audio, String>,
}

impl eframe::App for Window {
    fn logic(&mut self, context: &egui::Context, frame: &mut eframe::Frame) {
        let work = frame.info().cpu_usage.unwrap_or_default();
        let time = context.input(|input| input.time);
        self.meter.count(time, work);
        self.strain.count(time, work);

        let (is_typing, scene) = {
            let session = lock(&self.session);
            (session.shown().is_typing(), session.shown().scene())
        };
        self.times.finish(time, work, scene);
        if self.scene != scene {
            self.scene = scene;
            self.flight.reset();
        }
        if !is_typing {
            self.typed.clear();
        }

        let mut has_password = false;
        let (now, is_touching) = context.input(|input| {
            self.input.held = Buttons::default();
            self.holds_turbo = !is_typing && input.key_down(TURBO_KEY);
            if self.flight.go_on(input, &self.view) {
                self.is_settled = false;
                return (input.time, input.pointer.primary_down());
            }
            if is_typing {
                self.typed.extend(typed(input));
            } else {
                has_password = self.password.go_on(input);
            }
            // The letters of a name are not buttons.
            for (key, button) in KEYS.into_iter().filter(|_| !is_typing) {
                if input.key_down(key) {
                    self.input.held = self.input.held.with(button);
                }
                if goes_down(input, key) {
                    self.input.pressed = self.input.pressed.with(button);
                }
            }
            (input.time, input.pointer.primary_down())
        });

        if has_password {
            self.toggle_cheats();
        }
        if !is_typing && context.input(|input| goes_down(input, TURBO_TOGGLE_KEY)) {
            self.is_turbo = !self.is_turbo;
        }

        let key = context.input(|input| {
            STATE_KEYS
                .into_iter()
                .find_map(|(key, wish)| goes_down(input, key).then_some(wish))
        });
        if let Some(wish) = key.or(self.wish.take()) {
            self.fulfil(wish, now);
        }

        let start = Instant::now();
        for _ in 0..MOST_FRAMES {
            if self.due > now {
                break;
            }
            if self.touch_frames == 0 && !is_touching {
                self.input.touch = None;
            }
            self.advance(start);
            self.due += 1.0 / FRAME_RATE;

            if self.is_fast() && start.elapsed() > TURBO_BUDGET {
                break;
            }
        }
        self.times.add(Part::Step, start.elapsed());

        if self.due <= now {
            self.due = now;
        }
        let moves = self.show_moment(now) || self.flight.is_held();

        if context.input(|input| goes_down(input, PHOTO_KEY)) {
            self.take_photo();
        }
        let news = self.camera.go_on(&mut *self.keeper);
        if let Some(news) = news.or_else(|| self.shelf.problem().map(Err)) {
            self.notice.tell(news, now);
        }
        if !std::mem::replace(&mut self.has_started, true)
            && let Err(problem) = &self.audio
        {
            self.notice.tell(Err(problem.clone()), now);
        }
        self.notice.go_on(now);

        let card = Arc::clone(lock(&self.session).card());
        self.card_problem = self
            .keeper
            .keep_card(&card)
            .err()
            .map(|problem| format!("The game could not be saved to its file: {problem}"));

        // A slider has many values on its way.
        if !is_touching {
            self.settings_problem = self
                .keeper
                .keep_settings(&self.settings)
                .err()
                .map(|problem| format!("The options could not be saved to their file: {problem}"));
        }

        // Whatever moves is drawn as often as the display can show it.
        let wait = if moves { 0.0 } else { self.due - now };
        if self.settings.is_sharp && !self.is_fast() {
            self.strain.expect(now + wait);
        } else {
            self.strain.rest();
        }
        context.request_repaint_after(Duration::from_secs_f64(wait));
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let start = Instant::now();
        let (playback, draws) = {
            let session = lock(&self.session);
            if self.revision != Some(session.revision()) {
                self.options = session.options();
                self.revision = Some(session.revision());
            }
            (session.playback(), session.shown().is_live())
        };

        Panel::bottom("controls").show(ui, |ui| self.controls(ui, playback, draws));

        let background = egui::Frame::new().fill(Color32::BLACK);
        CentralPanel::default().frame(background).show(ui, |ui| {
            let density = ui.pixels_per_point();
            let [upper, lower] = arrange(ui.max_rect(), density, &self.settings);
            let scale = (upper.height() * density / SCREEN.y).round() as u32;
            self.strain.fit(scale);
            let is_smooth = match self.settings.antialiasing {
                Antialiasing::Automatic => !self.strain.is_high,
                Antialiasing::On => true,
                Antialiasing::Off => false,
            };
            if self.display.adapt(self.settings.is_sharp, scale, is_smooth) {
                self.is_settled = false;
                ui.ctx().request_repaint();
            }

            let wanted = (self.settings.layout, self.settings.has_gap);
            if self.fitted == wanted {
                self.scale = upper.height() / SCREEN.y;
            } else {
                fit_window(ui.ctx(), ui.max_rect(), self.scale, &self.settings);
                self.fitted = wanted;
            }

            if draws {
                self.show_screens(ui, upper, lower);
            } else {
                self.show_options(ui, upper.union(lower));
            }
            self.notice
                .show(ui.ctx(), ui.max_rect().center_top(), ui.max_rect().width());
        });
        self.times.add(Part::Controls, start.elapsed());
    }
}

impl Window {
    /// Fills a new window, and lets the game run in it.
    pub fn new(creation: &CreationContext<'_>, setup: Setup) -> Result<Self, Box<dyn Error>> {
        let Setup {
            session,
            data,
            settings,
            states,
            keeper,
            audio,
            times,
        } = setup;

        creation.egui_ctx.set_fonts(fonts());
        let view = Box::new(GameView::new(&data)?);
        let display = Display::new(creation, settings.is_sharp)?;
        let fitted = (settings.layout, settings.has_gap);
        let (options, scene) = {
            let mut session = lock(&session);
            apply(&settings, &mut session);
            session.handle(Request::Play);
            (session.options(), session.shown().scene())
        };
        if let Ok(audio) = &audio {
            audio.set_volume(settings.volume);
        }

        Ok(Self {
            session,
            data,
            view,
            display,
            camera: Camera::new(),
            meter: Meter::default(),
            strain: Strain::default(),
            times: times.map(Times::new).unwrap_or_default(),
            shelf: Shelf::new(states),
            wish: None,
            notice: Notice::default(),
            has_started: false,
            flight: Flight::new(),
            password: Password::default(),
            has_cheats: false,
            scene,
            stepped: [0.0; 2],
            step: f64::from(SCREENS) / FRAME_RATE,
            skips_steps: false,
            is_turbo: false,
            holds_turbo: false,
            is_settled: true,
            options,
            revision: None,
            due: 0.0,
            input: Input::default(),
            turned: 0.0,
            typed: VecDeque::new(),
            touch_frames: 0,
            problem: None,
            settings,
            fitted,
            scale: 1.0,
            keeper,
            card_problem: None,
            settings_problem: None,
            audio,
        })
    }

    /// Tells whether the game runs faster than the original.
    const fn is_fast(&self) -> bool {
        self.is_turbo || self.holds_turbo
    }

    /// Runs the game for as long as one frame of the DS takes, which is several frames with turbo.
    ///
    /// Work for the same picture began at `start`. If it takes too long, turbo is slower.
    fn advance(&mut self, start: Instant) {
        let speed = if self.is_fast() {
            self.settings.turbo_speed
        } else {
            1
        };
        let shown = speed.min(SCREENS);
        self.step = f64::from(SCREENS / shown) / FRAME_RATE;

        // How far things went over several steps says nothing about a single one.
        let skips_steps = speed > shown;
        if self.skips_steps && !skips_steps {
            self.view.cut();
        }
        self.skips_steps = skips_steps;

        for _ in shown..speed {
            if start.elapsed() > TURBO_BUDGET {
                break;
            }
            self.go_on(false);
        }
        for _ in 0..shown {
            self.go_on(true);
        }
    }

    /// Runs the game for one frame, and takes in what has changed if it `is_shown`.
    fn go_on(&mut self, is_shown: bool) {
        self.input.typed = self.typed.pop_front();
        let mut session = lock(&self.session);
        let layers = session.frame(self.input);
        let sounds = session.take_sounds();
        if let Ok(audio) = &mut self.audio {
            audio.follow(sounds, session.playback() == Playback::Running);
        }
        self.input.pressed = Buttons::default();
        self.input.tap = None;
        self.input.wheel.rows = 0;
        self.touch_frames = self.touch_frames.saturating_sub(1);

        // Both screens at once are not drawn again soon, as when the game stops.
        if !is_shown && layers.len() == 1 {
            return;
        }

        let renderer = if self.settings.is_sharp {
            Renderer::Hardware
        } else {
            Renderer::Software
        };
        // The lower screen can have a copy of the upper one.
        for &layer in layers.iter().rev() {
            match self.view.step(&self.data, session.shown(), layer, renderer) {
                Ok(_) => self.problem = None,
                Err(problem) => self.problem = Some(problem.to_string()),
            }
            self.stepped[layer] = self.due;
            self.is_settled = false;
        }

        // While the game runs the screens take turns, so both at once are another moment.
        if layers.len() > 1 {
            self.view.cut();
        }
    }

    /// Shows the screens as they are at a time, and tells whether anything on them moves.
    ///
    /// What moves follows one step behind the game, on its way from one step to the next.
    fn show_moment(&mut self, now: f64) -> bool {
        if self.is_settled {
            return false;
        }

        // Things can leap in steps that were not shown, so there is no way between those that were.
        let is_smooth = self.settings.is_smooth && !self.skips_steps;
        let shares = self.stepped.map(|stepped| {
            let share = ((now - stepped) / self.step).clamp(0.0, 1.0);
            if is_smooth {
                (share * f64::from(WHOLE)) as Share
            } else {
                WHOLE
            }
        });
        let moves = self.display.draw(
            &self.view,
            shares,
            self.flight.viewpoints(),
            &mut self.times,
        );
        self.is_settled = shares == [WHOLE; 2];

        moves
    }

    /// Does what the player wants with a save state.
    fn fulfil(&mut self, wish: Wish, now: f64) {
        let mut session = lock(&self.session);
        let outcome = self.shelf.fulfil(wish, &mut session, &mut *self.keeper);

        if matches!(wish, Wish::Load(_)) && outcome.is_ok() {
            self.flight.reset();
            self.typed.clear();
        }
        self.notice.tell(outcome, now);
    }

    /// Saves a picture of the screens, if the scene is drawn.
    fn take_photo(&mut self) {
        let scene = {
            let session = lock(&self.session);
            let game = session.shown();
            game.is_live().then(|| game.scene().to_string())
        };
        if let Some(scene) = scene {
            self.camera.take(scene, || self.display.shoot());
        }
    }

    fn controls(&mut self, ui: &mut Ui, playback: Playback, draws: bool) {
        // Narrow screens, such as those of phones, need more than one row.
        ui.horizontal_wrapped(|ui| {
            let (label, request) = match playback {
                Playback::Running => ("Pause", Request::Pause),
                _ => ("Play", Request::Play),
            };
            if ui.button(label).clicked() {
                lock(&self.session).handle(request);
            }

            let speed = self.settings.turbo_speed;
            if ui
                .add(Button::new("Turbo").selected(self.is_fast()))
                .on_hover_text(format!(
                    "Runs the game up to {speed} times as fast (`, or hold Space)"
                ))
                .clicked()
            {
                self.is_turbo = !self.is_turbo;
            }

            let config = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            MenuButton::new("Options")
                .config(config.clone())
                .ui(ui, |ui| self.settings_menu(ui));
            apply(&self.settings, &mut lock(&self.session));
            if self.has_cheats {
                MenuButton::new("Cheats")
                    .config(config.clone())
                    .ui(ui, |ui| self.cheats_menu(ui));
            }

            MenuButton::new("States").ui(ui, |ui| {
                if let Some(wish) = self.shelf.show(ui) {
                    self.wish = Some(wish);
                }
            });

            let photo = ui.add_enabled(draws, Button::new("Screenshot"));
            if photo
                .on_hover_text("Saves a picture of both screens (F2)")
                .clicked()
            {
                self.take_photo();
            }

            match &self.audio {
                Ok(audio) => {
                    ui.spacing_mut().slider_width = VOLUME_WIDTH;
                    if ui.available_size_before_wrap().x < VOLUME_WIDTH * 2.0 {
                        ui.end_row();
                    }
                    ui.label("Sound");
                    let slider =
                        Slider::new(&mut self.settings.volume, 0.0..=1.0).show_value(false);
                    if ui.add(slider).changed() {
                        audio.set_volume(self.settings.volume);
                    }
                }
                Err(problem) => {
                    // Without a mouse nothing hovers, so this has to open as well.
                    MenuButton::new("No sound")
                        .config(config.clone())
                        .ui(ui, |ui| ui.label(problem));
                }
            }

            MenuButton::new("Keys")
                .config(config)
                .ui(ui, |ui| ui.label(KEY_HELP));
            if self.settings.shows_rate {
                ui.add(Label::new(self.meter.text()).extend());
            }
            for problem in [&self.card_problem, &self.settings_problem]
                .into_iter()
                .flatten()
            {
                ui.colored_label(Color32::RED, problem);
            }
        });
    }

    /// Shows the cheats, or hides them and ends those that are on.
    fn toggle_cheats(&mut self) {
        /// A loud confirmation.
        const ANSWER: SoundRequest = SoundRequest::Effect {
            number: 18,
            volume: 127,
        };

        self.has_cheats = !self.has_cheats;
        let mut session = lock(&self.session);
        if !self.has_cheats {
            session.cheats = Cheats::default();
        }
        if let Ok(audio) = &mut self.audio {
            audio.follow(vec![ANSWER], session.playback() == Playback::Running);
        }
    }

    /// Lets the player cheat.
    fn cheats_menu(&self, ui: &mut Ui) {
        const GIFTS: [(Gift, &str, &str); 4] = [
            (Gift::Credits, "Most money", "Gives you 99,999,999 G."),
            (Gift::Fame, "Most fame", "Gives you 32,767 fame."),
            (
                Gift::DesignPoints,
                "Design points",
                "Gives you 30,000 points, for improving your flagship at the next space port.",
            ),
            (
                Gift::Blueprints,
                "All blueprints",
                "Gives you every ship, module, weapon, and fighter that has a price.",
            ),
        ];

        let mut session = lock(&self.session);
        let cheats = &mut session.cheats;
        for (is_on, name, about) in [
            (
                &mut cheats.spares_fleet,
                "Invincible fleet",
                "Keeps your ships and crews unharmed. Battles that the story wants you to lose may not end.",
            ),
            (
                &mut cheats.sinks_targets,
                "One hit sinks",
                "Every shot of your ships that hits its target destroys it.",
            ),
            (
                &mut cheats.fills_gauge,
                "Full command gauge",
                "Keeps your command gauge full in battle.",
            ),
            (
                &mut cheats.rests_crew,
                "No fatigue",
                "Your crews never get tired.",
            ),
            (
                &mut cheats.trains_crew,
                "Fast training",
                "Everybody with a post gains many levels in every battle.",
            ),
            (
                &mut cheats.avoids_enemies,
                "No random battles",
                "Only the story leads to battles on a voyage.",
            ),
        ] {
            ui.checkbox(is_on, name).on_hover_text(about);
        }

        ui.separator();
        let takes_gifts = session.takes_gifts();
        for (gift, name, about) in GIFTS {
            let button = ui.add_enabled(takes_gifts, Button::new(name));
            if button
                .on_hover_text(about)
                .on_disabled_hover_text("Only works in the middle of a game.")
                .clicked()
            {
                session.give(gift);
            }
        }
    }

    /// Lets the player see scenes from anywhere.
    fn flight_controls(&mut self, ui: &mut Ui) {
        let flight = ui
            .checkbox(&mut self.flight.is_on, "Free camera")
            .on_hover_text("Lets you fly through 3D scenes while you hold the right mouse button over a screen. Works while paused, too.");
        if flight.changed() {
            self.is_settled = false;
        }
        if !self.flight.is_on {
            return;
        }

        let speed = self.flight.speed();
        ui.weak(format!("Hold the right mouse button to fly\nSpeed: {speed:.1} units per second"))
            .on_hover_text("Mouse: turns\nW, A, S, D: fly\nE, Q: up, down\nWheel: changes the speed\nShift: flies faster");
        let lens = ui
            .checkbox(&mut self.flight.is_natural, "Natural lens")
            .on_hover_text("Keeps models in proportion, by looking at everything through one ordinary lens. The two screens no longer fit together then.");
        if lens.changed() {
            self.is_settled = false;
        }
        if ui.button("Reset camera").clicked() {
            self.flight.reset();
            self.is_settled = false;
        }
    }

    /// Lets the player change what is not part of the game.
    fn settings_menu(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        ui.checkbox(&mut settings.is_smooth, "Smooth")
            .on_hover_text("Interpolates drawing primitives so the game runs at your refresh rate (recommended).");
        ui.checkbox(&mut settings.is_sharp, "Hardware rendering")
            .on_hover_text(
                "Enables hardware rendering at a higher internal resolution (recommended).",
            );
        ui.horizontal(|ui| {
            let choice = &mut settings.antialiasing;
            ui.add_enabled_ui(settings.is_sharp, |ui| {
                ui.label("Antialiasing").on_hover_text(
                    "Smooths edges with hardware rendering. Automatic turns it off if the graphics card is too slow for it.",
                );
                ui.selectable_value(choice, Antialiasing::Automatic, "Automatic");
                ui.selectable_value(choice, Antialiasing::On, "On");
                ui.selectable_value(choice, Antialiasing::Off, "Off");
            });
        });
        ui.checkbox(&mut settings.lights_buttons, "Button animations")
            .on_hover_text("Enables cut animations on certain buttons.");
        ui.checkbox(&mut settings.widens_touch, "Larger touch areas")
            .on_hover_text("Makes some things easier to click, like the crew editor crew slot rows (recommended).");
        ui.checkbox(&mut settings.has_more_slots, "More save slots")
            .on_hover_text("Shows 30+1 save slots instead of 5+1. This never deletes the unshown ones! (recommended)");
        ui.checkbox(&mut settings.fixes_scripts, "Fix script bugs")
            .on_hover_text("Fixes mistakes in the original's event scripts (recommended). Needs a reload to take effect.");
        ui.checkbox(&mut settings.fixes_balance, "Fix balance bugs")
            .on_hover_text("Fixes mistakes in the rules of battles and voyages. Mostly makes the game harder. Needs a reload to take effect.");
        ui.checkbox(&mut settings.shows_rate, "Frame rate")
            .on_hover_text(
                "Shows the frames per second, and how long the processor takes for each.",
            );
        ui.checkbox(&mut settings.skips_logos, "Skip logos")
            .on_hover_text("Skips past the opening logos and film. Needs a reload to take effect.");

        ui.separator();
        ui.horizontal(|ui| {
            let layout = &mut settings.layout;
            ui.label("Screens");
            ui.selectable_value(layout, Layout::Stacked, "Stacked");
            ui.selectable_value(layout, Layout::SideBySide, "Side by side");
        });
        let gap = Checkbox::new(&mut settings.has_gap, "Gap between screens");
        ui.add_enabled(settings.layout == Layout::Stacked, gap)
            .on_hover_text("Shows roughly the same screen gap as the original console");

        ui.separator();
        self.flight_controls(ui);

        ui.separator();
        let settings = &mut self.settings;
        ui.horizontal(|ui| {
            let speed = &mut settings.text_speed;
            ui.label("Text");
            ui.selectable_value(speed, TextSpeed::Original, "Original");
            ui.selectable_value(speed, TextSpeed::Fast, "Fast");
            ui.selectable_value(speed, TextSpeed::Instant, "Instant");
        });
        ui.horizontal(|ui| {
            ui.label("Turbo").on_hover_text(
                "How fast the game runs with turbo, if your device can keep up. Music plays at its usual speed.",
            );
            for speed in TURBO_SPEEDS {
                ui.selectable_value(&mut settings.turbo_speed, speed, format!("{speed}×"));
            }
        });
    }

    fn show_screens(&mut self, ui: &mut Ui, upper: Rect, lower: Rect) {
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        for (layer, place) in [(LOWER, lower), (UPPER, upper)] {
            let texture = self.display.picture(layer);
            ui.painter().image(texture, place, whole, Color32::WHITE);
        }

        if let Some(problem) = &self.problem {
            let font = egui::FontId::proportional(16.0);
            let place = upper.center();
            ui.painter()
                .text(place, Align2::CENTER_CENTER, problem, font, Color32::RED);
        }

        // The menu lies over the lower screen, and a touch beside it only closes it.
        if Popup::is_any_open(ui.ctx()) {
            return;
        }

        // A press can end within the frame it starts in, so look for the event itself.
        let pressed = ui.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    ..
                } if lower.contains(*pos) => Some(*pos),
                _ => None,
            })
        });
        let on_screen = |pointer: Pos2| {
            let place = (pointer - lower.min) / lower.size() * SCREEN;
            [place.x as i32, place.y as i32]
        };
        let area = ui.max_rect();
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let turned = ui.input(|input| turned_rows(input, lower.height() / SCREEN.y));
        if self.flight.is_held() {
            self.flight.speed_up(turned);
            return;
        }

        let grabs = self.flight.is_on && ui.input(|input| input.pointer.secondary_pressed());
        let screens = [(LOWER, lower), (UPPER, upper)];
        let grabbed = pointer.filter(|_| grabs).and_then(|pointer| {
            screens
                .into_iter()
                .find(|(_, place)| place.contains(pointer))
        });
        if let Some((layer, _)) = grabbed {
            self.flight.hold(layer);
            ui.ctx().request_repaint();
        }

        if let Some(pointer) = pointer.filter(|pointer| area.contains(*pointer)) {
            self.turned += turned;
            self.input.wheel.rows += self.turned.trunc() as i32;
            self.input.wheel.at = on_screen(pointer);
            self.turned = self.turned.fract();
        }

        if let Some(pointer) = pressed {
            self.input.tap = Some(on_screen(pointer));
            self.input.touch = self.input.tap;
            self.touch_frames = TOUCH_FRAMES;
        } else if self.input.touch.is_some()
            && let Some(pointer) = ui.input(|input| input.pointer.interact_pos())
            && ui.input(|input| input.pointer.primary_down())
            && lower.contains(pointer)
        {
            self.input.touch = Some(on_screen(pointer));
        }
    }

    /// Stands in for a scene that is not drawn, with its choices as buttons.
    fn show_options(&self, ui: &mut Ui, place: Rect) {
        let builder = egui::UiBuilder::new().max_rect(place.shrink(24.0));

        ui.scope_builder(builder, |ui| {
            ui.heading(&self.options.scene);
            ui.label("This scene is not drawn yet.");
            for notice in &self.options.notices {
                ui.label(notice);
            }
            ui.add_space(12.0);

            for (choice, text) in self.options.choices.iter().enumerate() {
                if ui.button(text).clicked() {
                    lock(&self.session).handle(Request::Choose { choice });
                }
            }
        });
    }
}

/// Makes the game follow the settings that concern it.
fn apply(settings: &Settings, session: &mut Session) {
    session.text_speed = settings.text_speed;
    session.lights_buttons = settings.lights_buttons;
    session.widens_touch = settings.widens_touch;
    session.show_more_slots(settings.has_more_slots);
}

/// Tells whether a key goes down. The system repeats keys that are held, which does not count.
fn goes_down(input: &InputState, key: Key) -> bool {
    input.events.iter().any(|event| {
        matches!(event, egui::Event::Key { key: other, pressed: true, repeat: false, .. } if *other == key)
    })
}

/// Returns by how many rows the wheel was turned, on a screen of a scale. Down is above zero.
fn turned_rows(input: &InputState, scale: f32) -> f32 {
    /// Height of a row in most lists.
    const ROW_HEIGHT: f32 = 24.0;
    /// Rows that most lists show at once.
    const PAGE: f32 = 4.0;
    /// What browsers report for a notch of the wheel, in points and in lines.
    const NOTCH: [f32; 2] = [100.0, 3.0];

    let turns = input.events.iter().filter_map(|event| match event {
        egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
            MouseWheelUnit::Point if cfg!(target_family = "wasm") => -delta.y / NOTCH[0],
            MouseWheelUnit::Line if cfg!(target_family = "wasm") => -delta.y / NOTCH[1],
            MouseWheelUnit::Point => -delta.y / (ROW_HEIGHT * scale),
            MouseWheelUnit::Line => -delta.y,
            MouseWheelUnit::Page => -delta.y * PAGE,
        }),
        _ => None,
    });
    turns.sum()
}

/// Lists the keys that the player types for a name.
fn typed(input: &InputState) -> Vec<Typed> {
    let mut keys = Vec::new();
    for event in &input.events {
        match event {
            egui::Event::Text(text) => keys.extend(text.chars().map(Typed::Character)),
            egui::Event::Key {
                key: Key::Backspace,
                pressed: true,
                ..
            } => keys.push(Typed::Erase),
            egui::Event::Key {
                key: Key::Enter,
                pressed: true,
                repeat: false,
                ..
            } => keys.push(Typed::Accept),
            _ => {}
        }
    }
    keys
}

/// Returns the font of the window, for every kind of text.
fn fonts() -> FontDefinitions {
    const NAME: &str = "Ubuntu-Light";

    let mut fonts = FontDefinitions::empty();
    let font = FontData::from_static(epaint_default_fonts::UBUNTU_LIGHT);
    fonts.font_data.insert(NAME.to_owned(), Arc::new(font));
    for names in fonts.families.values_mut() {
        names.push(NAME.to_owned());
    }

    fonts
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(PoisonError::into_inner)
}
