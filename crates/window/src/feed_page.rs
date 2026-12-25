//! Prepares samples in a web page, whenever the device asks for them.

use std::sync::mpsc::Receiver;

use super::{Mixer, Order};

/// Carries out orders from now on, and returns what gives the device its samples, at a rate.
pub fn start(
    mut mixer: Mixer,
    _: u32,
    orders: Receiver<Order>,
) -> impl FnMut(usize) -> Vec<[f32; 2]> + Send {
    move |count| {
        orders.try_iter().for_each(|order| mixer.obey(order));

        // The game stands still while its page is not visible.
        if !mixer.is_running || is_hidden() {
            return Vec::new();
        }

        mixer.play(count)
    }
}

fn is_hidden() -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .is_some_and(|document| document.hidden())
}
