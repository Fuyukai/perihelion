//! Plays what the game asks to hear on the computer's own output.

use std::{
    error::Error,
    sync::{Arc, mpsc},
};

use cpal::{
    Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use perihelion_rom::Rom;
use perihelion_sound::{Request, Resampler, Speaker};

#[cfg(not(target_family = "wasm"))]
#[path = "feed_thread.rs"]
mod feed;
#[cfg(target_family = "wasm")]
#[path = "feed_page.rs"]
mod feed;

/// Samples that the game's rate gives at once.
const BLOCK: usize = 64;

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

        let (orders, received) = mpsc::channel();
        let mixer = Mixer::new(speaker, config.sample_rate);
        let supply = feed::start(mixer, config.sample_rate, received);
        let stream = match format {
            SampleFormat::F32 => connect::<f32>(&device, config, supply),
            SampleFormat::I16 => connect::<i16>(&device, config, supply),
            SampleFormat::I32 => connect::<i32>(&device, config, supply),
            SampleFormat::U8 => connect::<u8>(&device, config, supply),
            SampleFormat::U16 => connect::<u16>(&device, config, supply),
            _ => return Err(format!("the sound output wants samples as {format}").into()),
        }?;
        stream.play()?;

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
        // Without the other end there is no sound, but the game goes on.
        let _ = self.orders.send(order);
    }
}

/// Turns orders into samples for the device.
struct Mixer {
    speaker: Speaker,
    resampler: Resampler,
    block: [[i16; 2]; BLOCK],
    /// The next sample in the block.
    place: usize,
    is_running: bool,
    volume: f32,
}

impl Mixer {
    fn new(speaker: Speaker, rate: u32) -> Self {
        Self {
            speaker,
            resampler: Resampler::new(rate),
            block: [[0; 2]; BLOCK],
            place: BLOCK,
            is_running: false,
            volume: 1.0,
        }
    }

    fn obey(&mut self, order: Order) {
        match order {
            Order::Request(request) => self.speaker.ask(&request),
            Order::Run(runs) => self.is_running = runs,
            Order::Volume(volume) => self.volume = volume,
        }
    }

    /// Returns the next samples.
    fn play(&mut self, count: usize) -> Vec<[f32; 2]> {
        let Self {
            speaker,
            resampler,
            block,
            place,
            volume,
            ..
        } = self;

        let samples = (0..count).map(|_| {
            let sample = resampler.next(|| {
                if *place == BLOCK {
                    speaker.play(block);
                    *place = 0;
                }
                *place += 1;
                block[*place - 1]
            });
            sample.map(|side| (side * *volume).clamp(-1.0, 1.0))
        });
        samples.collect()
    }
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
