//! The game and its debugger inside a web page, which is served by `perihelion --browser`.
#![cfg(target_family = "wasm")]

mod keeper;

use std::sync::{Arc, Mutex, PoisonError};

use eframe::{
    WebOptions, WebRunner,
    egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew},
    wgpu::Backends,
};
use js_sys::{Function, Math};
use perihelion_debugger::{Answer, Outcome, Session};
use perihelion_game::{Card, Dice, GameData};
use perihelion_rom::Rom;
use perihelion_window::{Audio, Settings, Setup, Start, Window};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::keeper::PageKeeper;

/// The game in a page.
#[wasm_bindgen]
pub struct Player {
    rom: Arc<Rom>,
    data: Arc<GameData>,
    settings: Settings,
    session: Arc<Mutex<Session>>,
    keeper: PageKeeper,
    runner: WebRunner,
}

#[wasm_bindgen]
impl Player {
    /// Loads the game from its ROM and the contents of its card.
    ///
    /// `start` says in JSON how it starts. `keep` is called with a path and what is to be kept there,
    /// and returns a promise.
    #[wasm_bindgen(constructor)]
    pub fn new(rom: Vec<u8>, card: &[u8], start: &str, keep: Function) -> Result<Self, JsError> {
        // This also reports panics from now on.
        let runner = WebRunner::new();

        let start: Start = serde_json::from_str(start)?;
        let rom = Arc::new(Rom::from_image(rom)?);
        let data = Arc::new(GameData::load(Arc::clone(&rom))?);
        let card = Arc::new(Card::from_bytes(card));
        let dice = Dice {
            state: Math::random().to_bits(),
        };
        let session = start
            .session(&data, Arc::clone(&card), dice)
            .map_err(|problem| JsError::new(&problem.to_string()))?;

        Ok(Self {
            rom,
            data,
            keeper: PageKeeper::new(keep, card, start.settings.clone()),
            settings: start.settings,
            session: Arc::new(Mutex::new(session)),
            runner,
        })
    }

    /// Shows the game on a canvas, and lets it run. Browsers only allow sound after a click.
    pub async fn open(&self, canvas: HtmlCanvasElement) -> Result<(), JsValue> {
        let audio = Audio::open(Arc::clone(&self.rom));
        let setup = Setup {
            session: Arc::clone(&self.session),
            data: Arc::clone(&self.data),
            settings: self.settings.clone(),
            keeper: Box::new(self.keeper.clone()),
            audio: audio.map_err(|problem| format!("There is no sound: {problem}")),
        };

        let mut graphics = WgpuSetupCreateNew::without_display_handle();
        graphics.instance_descriptor.backends = Backends::GL;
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
            Outcome::Json | Outcome::Text => Ok(body),
            Outcome::Refused | Outcome::Unknown => Err(JsError::new(&body)),
        }
    }

    /// Returns why the game cannot go on, if it has failed.
    pub fn failure(&self) -> Option<String> {
        self.runner.panic_summary().map(|summary| summary.message())
    }
}
