//! Prepares samples on a thread, so that the device never waits for them.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

use super::{Mixer, Order};

/// Samples per second divided by this are kept ready.
const SHARE_READY: usize = 25;
/// How long to wait before looking for room again.
const PAUSE: Duration = Duration::from_millis(2);

/// Samples on their way to the device.
#[derive(Debug, Default)]
struct Queue {
    samples: VecDeque<[f32; 2]>,
    /// The most that the device has asked for at once.
    demand: usize,
}

/// Carries out orders from now on, and returns what gives the device its samples, at a rate.
pub fn start(
    mixer: Mixer,
    rate: u32,
    orders: Receiver<Order>,
) -> impl FnMut(usize) -> Vec<[f32; 2]> + Send {
    let queue = Arc::<Mutex<Queue>>::default();
    let filled = Arc::clone(&queue);
    thread::spawn(move || fill(mixer, rate, &orders, &filled));

    move |count| {
        let mut queue = lock(&queue);
        queue.demand = queue.demand.max(count);
        let ready = count.min(queue.samples.len());
        queue.samples.drain(..ready).collect()
    }
}

/// Keeps the queue filled until the other end of the orders is gone.
fn fill(mut mixer: Mixer, rate: u32, orders: &Receiver<Order>, queue: &Mutex<Queue>) {
    loop {
        let order = if mixer.is_running {
            orders.recv_timeout(PAUSE)
        } else {
            orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match order {
            Ok(order) => {
                mixer.obey(order);
                // More can be meant for the same moment.
                continue;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }

        let room = {
            let queue = lock(queue);
            let enough = (rate as usize / SHARE_READY).max(queue.demand * 2);
            enough.saturating_sub(queue.samples.len())
        };
        let samples = mixer.play(room);
        lock(queue).samples.extend(samples);
    }
}

fn lock(queue: &Mutex<Queue>) -> MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}
