//! Plays what the game asks to hear on the computer's own output.

use std::{
    collections::VecDeque,
    error::Error,
    sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc},
    thread,
    time::Duration,
};

use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use perihelion_rom::Rom;
use perihelion_sound::{Request, Resampler, Speaker};

/// Samples per second divided by this are kept ready.
const SHARE_READY: usize = 25;
/// Samples that the game's rate gives at once.
const BLOCK: usize = 64;
/// How long to wait before looking for room again.
const PAUSE: Duration = Duration::from_millis(2);

/// Sound output. It ends when this is dropped.
pub struct Audio {
    orders: mpsc::Sender<Order>,
    is_running: bool,
    _stream: Stream,
}

enum Order {
    Request(Request),
    Run(bool),
    Volume(f32),
}

/// Samples on their way to the device.
#[derive(Debug, Default)]
struct Queue {
    samples: VecDeque<[f32; 2]>,
    /// The most that the device has asked for at once.
    demand: usize,
}

impl Audio {
    /// Opens the output that the system prefers. It is silent until something is asked for.
    pub fn open(rom: Arc<Rom>) -> Result<Self, Box<dyn Error>> {
        let speaker = Speaker::new(rom)?;
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("there is no sound output")?;
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let config = StreamConfig::from(supported);

        let queue = Arc::<Mutex<Queue>>::default();
        let feed = Arc::clone(&queue);
        let stream = match format {
            SampleFormat::F32 => connect::<f32>(&device, config, feed),
            SampleFormat::I16 => connect::<i16>(&device, config, feed),
            SampleFormat::I32 => connect::<i32>(&device, config, feed),
            SampleFormat::U8 => connect::<u8>(&device, config, feed),
            SampleFormat::U16 => connect::<u16>(&device, config, feed),
            _ => return Err(format!("the sound output wants samples as {format}").into()),
        }?;
        stream.play()?;

        let (orders, received) = mpsc::channel();
        let rate = config.sample_rate;
        thread::spawn(move || fill(speaker, rate, &received, &queue));

        Ok(Self {
            orders,
            is_running: false,
            _stream: stream,
        })
    }

    /// Carries out requests. Everything stands still unless the game `is_running`.
    pub fn follow(&mut self, requests: Vec<Request>, is_running: bool) {
        for request in requests {
            self.send(Order::Request(request));
        }

        if self.is_running != is_running {
            self.is_running = is_running;
            self.send(Order::Run(is_running));
        }
    }

    /// Sets how loud everything is, where one is as loud as the original.
    pub fn set_volume(&self, volume: f32) {
        self.send(Order::Volume(volume));
    }

    fn send(&self, order: Order) {
        // Without the thread there is no sound, but the game goes on.
        let _ = self.orders.send(order);
    }
}

/// Connects the queue to the device, which plays silence whenever the queue is empty.
fn connect<Sample: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    queue: Arc<Mutex<Queue>>,
) -> Result<Stream, cpal::Error> {
    let channels = usize::from(config.channels);

    device.build_output_stream(
        config,
        move |output: &mut [Sample], _| {
            let mut queue = lock(&queue);
            queue.demand = queue.demand.max(output.len() / channels);

            for places in output.chunks_mut(channels) {
                let [left, right] = queue.samples.pop_front().unwrap_or_default();

                match places {
                    [only] => *only = Sample::from_sample((left + right) / 2.0),
                    [first, second, rest @ ..] => {
                        *first = Sample::from_sample(left);
                        *second = Sample::from_sample(right);
                        rest.fill(Sample::EQUILIBRIUM);
                    }
                    [] => {}
                }
            }
        },
        |problem| eprintln!("Sound output: {problem}"),
        None,
    )
}

/// Keeps the queue filled until the other end of the orders is gone.
fn fill(mut speaker: Speaker, rate: u32, orders: &mpsc::Receiver<Order>, queue: &Mutex<Queue>) {
    let mut resampler = Resampler::new(rate);
    let mut block = [[0; 2]; BLOCK];
    let mut place = BLOCK;
    let mut is_running = false;
    let mut volume = 1.0;

    loop {
        let order = if is_running {
            orders.recv_timeout(PAUSE)
        } else {
            orders
                .recv()
                .map_err(|_| mpsc::RecvTimeoutError::Disconnected)
        };
        match order {
            Ok(Order::Request(request)) => {
                speaker.ask(&request);
                // More can be meant for the same moment.
                continue;
            }
            Ok(Order::Run(runs)) => is_running = runs,
            Ok(Order::Volume(value)) => volume = value,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if !is_running {
            continue;
        }

        let room = {
            let queue = lock(queue);
            let enough = (rate as usize / SHARE_READY).max(queue.demand * 2);
            enough.saturating_sub(queue.samples.len())
        };
        let samples: Vec<_> = (0..room)
            .map(|_| {
                let sample = resampler.next(|| {
                    if place == BLOCK {
                        speaker.play(&mut block);
                        place = 0;
                    }
                    place += 1;
                    block[place - 1]
                });
                sample.map(|side| (side * volume).clamp(-1.0, 1.0))
            })
            .collect();
        lock(queue).samples.extend(samples);
    }
}

fn lock(queue: &Mutex<Queue>) -> MutexGuard<'_, Queue> {
    queue.lock().unwrap_or_else(PoisonError::into_inner)
}
