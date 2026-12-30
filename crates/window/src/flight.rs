use eframe::egui::{InputState, Key};
use perihelion_graphics::Viewpoint;
use perihelion_view::GameView;

/// Keys, and the way they fly: to the right, up, and back.
const KEYS: [(Key, [f64; 3]); 6] = [
    (Key::W, [0.0, 0.0, -1.0]),
    (Key::S, [0.0, 0.0, 1.0]),
    (Key::A, [-1.0, 0.0, 0.0]),
    (Key::D, [1.0, 0.0, 0.0]),
    (Key::E, [0.0, 1.0, 0.0]),
    (Key::Q, [0.0, -1.0, 0.0]),
];
/// Speed at the start, in units of models per second.
const FIRST_SPEED: f64 = 8.0;

/// Cameras for both screens that the player can fly through scenes.
#[derive(Debug)]
pub struct Flight {
    /// Whether scenes are seen from these cameras.
    pub is_on: bool,
    /// Whether everything is seen through one lens that keeps proportions.
    pub is_natural: bool,
    viewpoints: [Viewpoint; 2],
    /// The screen whose camera is being flown.
    held: Option<usize>,
    /// Units of models per second.
    speed: f64,
}

impl Flight {
    /// Creates cameras that are where those of the scenes are.
    pub fn new() -> Self {
        Self {
            is_on: false,
            is_natural: false,
            viewpoints: [Viewpoint::default(); 2],
            held: None,
            speed: FIRST_SPEED,
        }
    }

    /// Starts to fly the camera of a screen.
    pub const fn hold(&mut self, layer: usize) {
        self.held = Some(layer);
    }

    /// Tells whether the player flies one of the cameras.
    pub const fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// Returns how fast cameras fly, in units of models per second.
    pub const fn speed(&self) -> f64 {
        self.speed
    }

    /// Puts the cameras back to where those of the scenes are.
    pub fn reset(&mut self) {
        self.viewpoints = [Viewpoint::default(); 2];
    }

    /// Returns where each screen is seen from, if not from the camera of its scene.
    pub fn viewpoints(&self) -> [Option<Viewpoint>; 2] {
        self.viewpoints.map(|viewpoint| {
            let viewpoint = Viewpoint {
                is_natural: self.is_natural,
                ..viewpoint
            };
            (self.is_on && !viewpoint.is_usual()).then_some(viewpoint)
        })
    }

    /// Makes the cameras faster, or slower for rows above zero.
    pub fn speed_up(&mut self, rows: f32) {
        const STEP: f64 = 1.5;

        let speed = self.speed * STEP.powf(f64::from(-rows));
        self.speed = speed.clamp(0.01, 1000.0);
    }

    /// Flies the camera that is held, and tells whether there is one.
    ///
    /// It turns as slowly as the narrowest lens on its screen needs.
    pub fn go_on(&mut self, input: &InputState, view: &GameView) -> bool {
        /// Radians for each point that the pointer moves, for a height of the view of one.
        const TURN: f64 = 0.006;
        const FASTER: f64 = 4.0;
        const UNIT: f64 = 4096.0;

        if !self.is_on || !input.pointer.secondary_down() {
            self.held = None;
        }
        let Some(layer) = self.held else {
            return false;
        };

        let height = view.narrowest_view(layer).filter(|_| !self.is_natural);
        let turn = TURN * height.unwrap_or(Viewpoint::NATURAL_HEIGHT);
        let viewpoint = &mut self.viewpoints[layer];
        let drag = input.pointer.delta();
        viewpoint.yaw += f64::from(drag.x) * turn;
        viewpoint.pitch -= f64::from(drag.y) * turn;

        let boost = if input.modifiers.shift { FASTER } else { 1.0 };
        let distance = self.speed * boost * f64::from(input.stable_dt) * UNIT;
        for (_, way) in KEYS.into_iter().filter(|(key, _)| input.key_down(*key)) {
            viewpoint.fly(way.map(|part| part * distance));
        }

        true
    }
}
