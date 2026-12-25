use std::sync::Arc;

use perihelion_rom::Rom;
use perihelion_window::Mixer;
use wasm_bindgen::prelude::*;

/// The sound of the game, for a thread of its own.
#[wasm_bindgen]
pub struct Sound {
    mixer: Mixer,
}

#[wasm_bindgen]
impl Sound {
    /// Opens the sounds of a ROM, for an output with a number of samples per second.
    #[wasm_bindgen(constructor)]
    pub fn new(rom: Vec<u8>, rate: u32) -> Result<Self, JsError> {
        let rom = Arc::new(Rom::from_image(rom)?);

        Ok(Self {
            mixer: Mixer::new(rom, rate)?,
        })
    }

    /// Carries out an order in JSON.
    pub fn obey(&mut self, order: &str) -> Result<(), JsError> {
        self.mixer.obey(serde_json::from_str(order)?);
        Ok(())
    }

    /// Returns the next samples, for the left and the right in turn. They are silent while the game stands still.
    pub fn play(&mut self, count: usize) -> Vec<f32> {
        if !self.mixer.is_running() {
            return vec![0.0; count * 2];
        }

        self.mixer.play(count).into_flattened()
    }
}
