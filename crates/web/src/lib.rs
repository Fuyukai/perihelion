//! The game and its debugger inside a web page, which is served by `perihelion --browser`.
#![cfg(target_family = "wasm")]

mod keeper;
mod sound;

use std::sync::{Arc, Mutex, PoisonError};

use eframe::{
    WebOptions, WebRunner,
    egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew},
    wgpu::{Backends, DeviceDescriptor},
};
use js_sys::{Function, Math, Uint8Array};
use perihelion_debugger::{Answer, Outcome, Session};
use perihelion_game::{Card, Dice, GameData};
use perihelion_rom::Rom;
use perihelion_window::{Audio, Order, Settings, Setup, Start, Window};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::keeper::PageKeeper;

/// The game in a page.
#[wasm_bindgen]
pub struct Player {
    data: Arc<GameData>,
    settings: Settings,
    states: Vec<Vec<u8>>,
    session: Arc<Mutex<Session>>,
    keeper: PageKeeper,
    runner: WebRunner,
}

#[wasm_bindgen]
impl Player {
    /// Loads the game from its ROM, the contents of its card, those of the slots beside it, and the save states,
    /// which are empty where there is none.
    ///
    /// `start` says in JSON how it starts. `keep` is called with a path and what is to be kept there,
    /// and returns a promise.
    #[wasm_bindgen(constructor)]
    pub fn new(
        rom: Vec<u8>,
        card: &[u8],
        more: &[u8],
        states: Vec<Uint8Array>,
        start: &str,
        keep: Function,
    ) -> Result<Self, JsError> {
        // This also reports panics from now on.
        let runner = WebRunner::new();

        let start: Start = serde_json::from_str(start)?;
        let rom = Arc::new(Rom::from_image(rom)?);
        let data = start.data(rom);
        let data = Arc::new(data.map_err(|problem| JsError::new(&problem.to_string()))?);
        let card = Arc::new(Card::from_bytes(card).with_more(more));
        let dice = Dice {
            state: Math::random().to_bits(),
        };
        let session = start
            .session(&data, Arc::clone(&card), dice)
            .map_err(|problem| JsError::new(&problem.to_string()))?;

        Ok(Self {
            data,
            keeper: PageKeeper::new(keep, card, start.settings.clone()),
            settings: start.settings,
            states: states.iter().map(Uint8Array::to_vec).collect(),
            session: Arc::new(Mutex::new(session)),
            runner,
        })
    }

    /// Shows the game on a canvas, and lets it run.
    ///
    /// `sound` is a function that is called with every order for a [`Sound`](sound::Sound), or a text that says
    /// why there is no sound.
    pub async fn open(&self, canvas: HtmlCanvasElement, sound: JsValue) -> Result<(), JsValue> {
        let audio = sound
            .dyn_into::<Function>()
            .map(|send| Audio::new(move |order| send_order(&send, &order)))
            .map_err(|problem| problem.as_string().unwrap_or_default());
        let setup = Setup {
            session: Arc::clone(&self.session),
            data: Arc::clone(&self.data),
            settings: self.settings.clone(),
            states: self.states.clone(),
            keeper: Box::new(self.keeper.clone()),
            audio,
            times: None,
        };

        let mut graphics = WgpuSetupCreateNew::without_display_handle();
        graphics.instance_descriptor.backends = Backends::GL;
        // Browsers can offer less than what is usual for WebGL2, and it is enough.
        graphics.device_descriptor = Arc::new(|adapter| DeviceDescriptor {
            required_limits: adapter.limits(),
            ..DeviceDescriptor::default()
        });
        let options = WebOptions {
            wgpu_options: WgpuConfiguration {
                wgpu_setup: WgpuSetup::CreateNew(graphics),
                ..WgpuConfiguration::default()
            },
            ..WebOptions::default()
        };

        let create: eframe::AppCreator<'static> =
            Box::new(|creation| match Window::new(creation, setup) {
                Ok(window) => Ok(Box::new(window)),
                Err(problem) => Err(problem.to_string().into()),
            });
        self.runner.start(canvas, options, create).await
    }

    /// Tells the debugger what it asks for by a path. Some paths need a question in JSON.
    pub fn answer(&self, path: &str, question: Option<String>) -> Result<String, JsError> {
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let Answer { outcome, body } = session.answer(path, question.as_deref());

        match outcome {
            Outcome::Json => Ok(body),
            Outcome::Refused | Outcome::Unknown => Err(JsError::new(&body)),
        }
    }

    /// Returns why the game cannot go on, if it has failed.
    pub fn failure(&self) -> Option<String> {
        self.runner.panic_summary().map(|summary| summary.message())
    }
}

fn send_order(send: &Function, order: &Order) {
    let Ok(order) = serde_json::to_string(order) else {
        return;
    };
    // Without the other end there is no sound, but the game goes on.
    let _ = send.call1(&JsValue::NULL, &order.into());
}
