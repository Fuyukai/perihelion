//! Hands what the game asks to hear to whatever plays it.

use perihelion_sound::Request;
use serde::{Deserialize, Serialize};

/// The way to the sound output.
pub struct Audio {
    send: Box<dyn Fn(Order)>,
    is_running: bool,
}

/// Something for a [`Mixer`](crate::Mixer) to do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Order {
    /// Carries out a request of the game.
    Request(Request),
    /// Lets everything go on, or stand still.
    Run(bool),
    /// Sets how loud everything is, where one is as loud as the original.
    Volume(f32),
}

impl Audio {
    /// Uses an output that takes orders. It is silent until something is asked for.
    pub fn new(send: impl Fn(Order) + 'static) -> Self {
        Self {
            send: Box::new(send),
            is_running: false,
        }
    }

    /// Carries out requests. Everything stands still unless the game `is_running`.
    pub fn follow(&mut self, requests: Vec<Request>, is_running: bool) {
        for request in requests {
            (self.send)(Order::Request(request));
        }

        if self.is_running != is_running {
            self.is_running = is_running;
            (self.send)(Order::Run(is_running));
        }
    }

    /// Sets how loud everything is, where one is as loud as the original.
    pub fn set_volume(&self, volume: f32) {
        (self.send)(Order::Volume(volume));
    }
}
