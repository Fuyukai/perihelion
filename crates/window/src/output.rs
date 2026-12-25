//! Plays sound on the computer's own output. A thread prepares it, so that the device never waits.

use std::{
    collections::VecDeque,
    error::Error,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{self, Receiver, RecvTimeoutError},
    },
    thread,
    time::Duration,
};

use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use perihelion_rom::Rom;

use crate::{Audio, Mixer, Order};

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

impl Audio {
    /// Opens the output that the system prefers, for the sounds of a ROM.
    pub fn open(rom: Arc<Rom>) -> Result<Self, Box<dyn Error>> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("there is no sound output")?;
        let supported = device.default_output_config()?;
        let format = supported.sample_format();
        let config = StreamConfig::from(supported);

        let (orders, received) = mpsc::channel();
        let mixer = Mixer::new(rom, config.sample_rate)?;
        let supply = start(mixer, config.sample_rate, received);
        let stream = match format {
            SampleFormat::F32 => connect::<f32>(&device, config, supply),
            SampleFormat::I16 => connect::<i16>(&device, config, supply),
            SampleFormat::I32 => connect::<i32>(&device, config, supply),
            SampleFormat::U8 => connect::<u8>(&device, config, supply),
            SampleFormat::U16 => connect::<u16>(&device, config, supply),
            _ => return Err(format!("the sound output wants samples as {format}").into()),
        }?;
        stream.play()?;

        Ok(Self::new(move |order| {
            // The stream ends when it is dropped.
            let _stream = &stream;
            // Without the other end there is no sound, but the game goes on.
            let _ = orders.send(order);
        }))
    }
}

/// Carries out orders from now on, and returns what gives the device its samples, at a rate.
fn start(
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
        let order = if mixer.is_running() {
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

/// Connects the device to something that supplies any number of samples. Missing ones are silent.
fn connect<Sample: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    mut supply: impl FnMut(usize) -> Vec<[f32; 2]> + Send + 'static,
) -> Result<Stream, cpal::Error> {
    let channels = usize::from(config.channels);

    device.build_output_stream(
        config,
        move |output: &mut [Sample], _| {
            let mut samples = supply(output.len() / channels).into_iter();

            for places in output.chunks_mut(channels) {
                let [left, right] = samples.next().unwrap_or_default();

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
