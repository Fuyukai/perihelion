use std::{
    borrow::Cow,
    collections::VecDeque,
    error::Error,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use eframe::egui::{
    self, Align2, CentralPanel, Color32, ColorImage, InputState, Key, MouseWheelUnit, Panel,
    PointerButton, Popup, PopupCloseBehavior, Pos2, Rect, Slider, TextureHandle, TextureOptions,
    Ui, Vec2, ViewportBuilder,
    containers::menu::{MenuButton, MenuConfig},
    vec2,
};
use perihelion_debugger::{Playback, Request, Session, view::Options};
use perihelion_game::{Buttons, GameData, Input, TextSpeed, Typed};
use perihelion_graphics::{Frame, HEIGHT, Share, WIDTH};
use perihelion_view::GameView;

use crate::{
    audio::Audio,
    settings::{Settings, SettingsFile},
    storage::Storage,
};

/// Frames that the DS shows in a second.
const FRAME_RATE: f64 = 59.8261;
/// Frames to catch up on at once. When more are due, the game slows down instead.
const MOST_FRAMES: usize = 4;
/// Seconds from one step of a screen to the next, since the two take turns.
const STEP: f64 = 2.0 / FRAME_RATE;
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
/// Frames that a touch lasts at least, so that both screens have had their turn.
const TOUCH_FRAMES: u32 = 2;

const SCREEN: Vec2 = vec2(WIDTH as f32, HEIGHT as f32);
const LOWER: usize = 0;
const UPPER: usize = 1;

/// The window in which the game is played.
struct Window {
    session: Arc<Mutex<Session>>,
    data: Arc<GameData>,
    view: GameView,
    /// Pictures of the lower and the upper screen.
    screens: [TextureHandle; 2],
    /// Times at which the last steps of the screens were due.
    stepped: [f64; 2],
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
    storage: Storage,
    /// Why the last save could not be written to the file.
    storage_problem: Option<String>,
    settings: Settings,
    settings_file: SettingsFile,
    /// Why the settings could not be written to their file.
    settings_problem: Option<String>,
    /// The sound output, or why there is none.
    audio: Result<Audio, String>,
}

/// Opens the window, and runs the session's game in it until it is closed.
pub fn open(
    session: Arc<Mutex<Session>>,
    data: Arc<GameData>,
    storage: Storage,
    settings_file: SettingsFile,
    audio: Result<Audio, String>,
) -> Result<(), Box<dyn Error>> {
    let view = GameView::new(&data)?;
    let options = lock(&session).options();
    lock(&session).handle(Request::Play);

    let settings = settings_file.settings().clone();
    apply(&settings, &mut lock(&session));
    if let Ok(audio) = &audio {
        audio.set_volume(settings.volume);
    }

    let size = vec2(SCREEN.x * 2.0, SCREEN.y * 4.0 + 36.0);
    let native = eframe::NativeOptions {
        viewport: ViewportBuilder::default().with_inner_size(size),
        ..Default::default()
    };

    eframe::run_native(
        "Perihelion",
        native,
        Box::new(move |creation| {
            let black = ColorImage::filled([WIDTH, HEIGHT], Color32::BLACK);
            let screens = ["lower", "upper"].map(|name| {
                let picture = black.clone();
                creation
                    .egui_ctx
                    .load_texture(name, picture, TextureOptions::NEAREST)
            });

            Ok(Box::new(Window {
                session,
                data,
                view,
                screens,
                stepped: [0.0; 2],
                is_settled: true,
                options,
                revision: None,
                due: 0.0,
                input: Input::default(),
                turned: 0.0,
                typed: VecDeque::new(),
                touch_frames: 0,
                problem: None,
                storage,
                storage_problem: None,
                settings,
                settings_file,
                settings_problem: None,
                audio,
            }))
        }),
    )?;

    Ok(())
}

impl eframe::App for Window {
    fn logic(&mut self, context: &egui::Context, _: &mut eframe::Frame) {
        let is_typing = lock(&self.session).shown().is_typing();
        if !is_typing {
            self.typed.clear();
        }

        let (now, is_touching) = context.input(|input| {
            self.input.held = Buttons::default();
            if is_typing {
                self.typed.extend(typed(input));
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

        for _ in 0..MOST_FRAMES {
            if self.due > now {
                break;
            }
            if self.touch_frames == 0 && !is_touching {
                self.input.touch = None;
            }
            self.go_on();
            self.due += 1.0 / FRAME_RATE;
        }

        if self.due <= now {
            self.due = now;
        }
        let moves = self.show_moment(now);

        let card = Arc::clone(lock(&self.session).card());
        self.storage_problem = self
            .storage
            .store(&card)
            .err()
            .map(|problem| format!("The game could not be saved to its file: {problem}"));

        // A slider has many values on its way.
        if !is_touching {
            self.settings_problem = self
                .settings_file
                .store(&self.settings)
                .err()
                .map(|problem| format!("The options could not be saved to their file: {problem}"));
        }

        // Whatever moves is drawn as often as the display can show it.
        let wait = if moves { 0.0 } else { self.due - now };
        context.request_repaint_after(Duration::from_secs_f64(wait));
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let (playback, draws) = {
            let session = lock(&self.session);
            if self.revision != Some(session.revision()) {
                self.options = session.options();
                self.revision = Some(session.revision());
            }
            (session.playback(), session.shown().is_live())
        };

        Panel::bottom("controls").show(ui, |ui| self.controls(ui, playback));

        let background = egui::Frame::new().fill(Color32::BLACK);
        CentralPanel::default().frame(background).show(ui, |ui| {
            let [upper, lower] = arrange(ui.max_rect(), ui.pixels_per_point());

            if draws {
                self.show_screens(ui, upper, lower);
            } else {
                self.show_options(ui, upper.union(lower));
            }
        });
    }
}

impl Window {
    /// Runs the game for one frame, and takes in what has changed.
    fn go_on(&mut self) {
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

        // The lower screen can have a copy of the upper one.
        for &layer in layers.iter().rev() {
            match self.view.step(&self.data, session.shown(), layer) {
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

        let is_smooth = self.settings.is_smooth;
        let shares = self.stepped.map(|stepped| {
            let share = ((now - stepped) / STEP).clamp(0.0, 1.0);
            if is_smooth {
                (share * f64::from(WHOLE)) as Share
            } else {
                WHOLE
            }
        });
        let frames = self.view.between(shares);
        let moves = frames
            .iter()
            .any(|frame| matches!(frame, Some(Cow::Owned(_))));

        for (screen, frame) in self.screens.iter_mut().zip(frames) {
            if let Some(frame) = frame {
                screen.set(image(&frame), TextureOptions::NEAREST);
            }
        }
        self.is_settled = shares == [WHOLE; 2];

        moves
    }

    fn controls(&mut self, ui: &mut Ui, playback: Playback) {
        ui.horizontal_centered(|ui| {
            let (label, request) = match playback {
                Playback::Running => ("Pause", Request::Pause),
                _ => ("Play", Request::Play),
            };
            if ui.button(label).clicked() {
                lock(&self.session).handle(request);
            }

            let config = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            MenuButton::new("Options")
                .config(config)
                .ui(ui, |ui| self.settings_menu(ui));
            apply(&self.settings, &mut lock(&self.session));

            match &self.audio {
                Ok(audio) => {
                    ui.label("Sound");
                    let slider = Slider::new(&mut self.settings.volume, 0.0..=1.0).show_value(false);
                    if ui.add(slider).changed() {
                        audio.set_volume(self.settings.volume);
                    }
                }
                Err(problem) => {
                    ui.weak("No sound").on_hover_text(problem);
                }
            }

            ui.weak("Keys")
                .on_hover_text("Z: A\nB: B\nEnter: Start\nQ: L\nW or X: R\nArrows: Up, Down, Left, Right\nWheel: scrolls, or moves the view\nA ship's name can be typed");
            for problem in [&self.storage_problem, &self.settings_problem]
                .into_iter()
                .flatten()
            {
                ui.colored_label(Color32::RED, problem);
            }
        });
    }

    /// Lets the player change what is not part of the game.
    fn settings_menu(&mut self, ui: &mut Ui) {
        let settings = &mut self.settings;
        ui.checkbox(&mut settings.is_smooth, "Smooth")
            .on_hover_text("Everything moves as smoothly as the display can show it");
        ui.checkbox(&mut settings.lights_buttons, "Lit buttons")
            .on_hover_text("Buttons light up whenever they are pressed");
        ui.checkbox(&mut settings.widens_touch, "Large touch areas")
            .on_hover_text("The whole row of a post on the crew's chart can be touched");
        ui.checkbox(&mut settings.skips_logos, "Skip logos")
            .on_hover_text(
                "The program starts at the title screen, without the logos and the opening",
            );

        ui.separator();
        ui.horizontal(|ui| {
            let speed = &mut settings.text_speed;
            ui.label("Text");
            ui.selectable_value(speed, TextSpeed::Original, "Original");
            ui.selectable_value(speed, TextSpeed::Fast, "Fast");
            ui.selectable_value(speed, TextSpeed::Instant, "Instant");
        });
    }

    fn show_screens(&mut self, ui: &mut Ui, upper: Rect, lower: Rect) {
        let whole = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        for (layer, place) in [(LOWER, lower), (UPPER, upper)] {
            let texture = self.screens[layer].id();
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
        if let Some(pointer) = pointer.filter(|pointer| area.contains(*pointer)) {
            self.turned += ui.input(|input| turned_rows(input, lower.height() / SCREEN.y));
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
}

/// Places the upper and the lower screen in an area, as large as whole pixels allow.
fn arrange(area: Rect, density: f32) -> [Rect; 2] {
    let room = area.size() * density / vec2(SCREEN.x, SCREEN.y * 2.0);
    let fit = room.min_elem();
    let scale = if fit < 1.0 { fit } else { fit.floor() } / density;
    let size = SCREEN * scale;

    let corner = area.center() - vec2(size.x / 2.0, size.y);
    let corner = Pos2::new(
        (corner.x * density).round() / density,
        (corner.y * density).round() / density,
    );

    [0.0, size.y].map(|down| Rect::from_min_size(corner + vec2(0.0, down), size))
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

    let turns = input.events.iter().filter_map(|event| match event {
        egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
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

fn image(frame: &Frame) -> ColorImage {
    let widen = |component: u8| component << 2 | component >> 4;
    // The original alternates between both. The copy is steady, and also what it shows last.
    let pixels = frame
        .copied()
        .map(|[red, green, blue]| Color32::from_rgb(widen(red), widen(green), widen(blue)))
        .collect();

    ColorImage::new([WIDTH, HEIGHT], pixels)
}

fn lock(session: &Mutex<Session>) -> MutexGuard<'_, Session> {
    session.lock().unwrap_or_else(PoisonError::into_inner)
}
