//! Draws a moment of every scene with the graphics card, and compares it with the usual picture.
//!
//! The arguments are a ROM, a save, a directory for the pictures, and how many times larger than
//! the original they are. Without the last two it only compares.

#[path = "../../digest/src/battles.rs"]
mod battles;
#[path = "../../digest/src/starts.rs"]
mod starts;

use std::{env, error::Error, fs, path::PathBuf, time::Instant};

use perihelion_game::{Dice, Game, Input};
use perihelion_gpu::{Album, Painter, Part, Screen};
use perihelion_graphics::{Frame, HEIGHT, WIDTH};
use perihelion_script::Scene;
use perihelion_view::{GameView, Renderer};
use wgpu::{
    BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Device, DeviceDescriptor, Instance,
    InstanceDescriptor, Limits, MapMode, PollType, Queue, RequestAdapterOptions,
    TexelCopyBufferInfo, TexelCopyBufferLayout,
};

use battles::{battles, fight};
use starts::{PASSES, input, load, starts};

/// Passes between two moments that are compared.
const INTERVAL: usize = 100;
/// Passes before them that are drawn as well, since pictures are made from earlier ones.
const RUN_UP: usize = 8;
/// The share of a step that is over when the next one begins.
const WHOLE: i32 = 4096;

fn main() -> Result<(), Box<dyn Error>> {
    let (data, card) = load()?;
    let directory = env::args().nth(3).map(PathBuf::from);
    let scale = env::args().nth(4).map_or(Ok(4), |scale| scale.parse())?;

    let (device, queue) = pollster::block_on(open())?;
    let painter = Painter::new(device.clone(), queue.clone());
    let mut screens = [(); 2].map(|()| Screen::new(&painter, scale, true));

    let scenes = starts(&data, &card).into_iter();
    let scenes = scenes.filter(|game| game.scene() != Scene::Game);
    let scenes = scenes.map(|game| (game, input as fn(usize) -> Input));
    let title = Game::at_title(&data, card.clone(), Dice { state: 1 });
    let battles = battles(&data, title).into_iter();
    let battles = battles.map(|game| (game, fight as fn(usize) -> Input));

    for (mut game, input) in scenes.chain(battles) {
        let scene = game.scene();
        let mut usual = GameView::new(&data)?;
        let mut view = GameView::new(&data)?;
        let mut album = Album::new(&painter);
        let mut worst = [(0.0, 0); 2];
        let mut time = 0.0;
        let mut count = 0;

        for pass in 0..PASSES {
            if game.scene() != scene {
                break;
            }
            let layer = (pass + 1) % 2;
            game.pass(&data, input(pass), layer == 0);
            usual.step(&data, &game, layer, Renderer::Software)?;
            view.step(&data, &game, layer, Renderer::Hardware)?;
            let is_compared = pass % INTERVAL <= 1;
            if !is_compared && pass % INTERVAL < INTERVAL - RUN_UP {
                continue;
            }

            let [lower, upper] = view.moments([WHOLE; 2], [None; 2]);
            let Some(moment) = [lower, upper].into_iter().nth(layer).flatten() else {
                continue;
            };
            let part = Part {
                mesh: moment.mesh.as_ref(),
                picture: &moment.picture,
                glitter: moment.glitter,
                keepsake: moment.keepsake,
            };
            let screen = &mut screens[layer];
            let start = Instant::now();
            painter.submit(painter.prepare(&mut album, [(&mut *screen, part)]));
            if !is_compared {
                continue;
            }
            let pixels = read(&device, &queue, screen)?;
            time += start.elapsed().as_secs_f64() * 1000.0;
            count += 1;

            let Some(frame) = usual.frame(layer) else {
                continue;
            };
            let difference = compare(frame, &pixels, scale as usize);
            if difference >= worst[layer].0 {
                worst[layer] = (difference, pass);
                if let Some(directory) = &directory {
                    let name = format!("{scene}{layer}");
                    let size = [WIDTH, HEIGHT].map(|side| side * scale as usize);
                    fs::create_dir_all(directory)?;
                    save(directory.join(format!("{name}-sharp.ppm")), size, &pixels)?;
                    let usual: Vec<_> = frame.drawn().map(|colour| colour.map(widen)).collect();
                    save(
                        directory.join(format!("{name}-usual.ppm")),
                        [WIDTH, HEIGHT],
                        &usual,
                    )?;
                }
            }
        }

        let [lower, upper] = worst;
        println!(
            "{scene:10} upper {:5.2} at {:3}, lower {:5.2} at {:3}, {:5.1} ms",
            upper.0,
            upper.1,
            lower.0,
            lower.1,
            time / f64::from(count.max(1)),
        );
    }

    Ok(())
}

async fn open() -> Result<(Device, Queue), Box<dyn Error>> {
    let instance = Instance::new(InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = instance
        .request_adapter(&RequestAdapterOptions::default())
        .await?;
    let info = adapter.get_info();
    println!("{} with {}", info.name, info.backend);

    // Nothing may need more than browsers offer.
    let limits = Limits {
        max_texture_dimension_2d: 8192,
        ..Limits::downlevel_webgl2_defaults()
    };
    let description = DeviceDescriptor {
        required_limits: limits,
        ..DeviceDescriptor::default()
    };
    Ok(adapter.request_device(&description).await?)
}

/// Reads the pixels of a screen row by row.
fn read(device: &Device, queue: &Queue, screen: &Screen) -> Result<Vec<[u8; 3]>, Box<dyn Error>> {
    let texture = screen.view().texture();
    let width = (texture.width() * 4).next_multiple_of(256);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: u64::from(width * texture.height()),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    queue.submit([encoder.finish()]);

    buffer.map_async(MapMode::Read, .., |result| {
        result.expect("the buffer can be read")
    });
    device.poll(PollType::wait_indefinitely())?;
    let bytes = buffer.get_mapped_range(..)?;
    let row = texture.width() as usize * 4;
    let rows = bytes.chunks(width as usize).map(|bytes| &bytes[..row]);

    Ok(rows
        .flat_map(|row| row.as_chunks::<4>().0)
        .map(|[red, green, blue, _]| [*red, *green, *blue])
        .collect())
}

/// Returns the mean difference of the components, of 255, after making the larger picture small.
fn compare(frame: &Frame, pixels: &[[u8; 3]], scale: usize) -> f64 {
    let mut sum = 0.0;
    for (at, usual) in frame.drawn().enumerate() {
        let [x, y] = [at % WIDTH, at / WIDTH].map(|part| part * scale);
        for component in 0..3 {
            let rows = (y..y + scale).map(|y| y * WIDTH * scale);
            let total: u32 = rows
                .flat_map(|row| &pixels[row + x..row + x + scale])
                .map(|pixel| u32::from(pixel[component]))
                .sum();
            let mean = f64::from(total) / (scale * scale) as f64;
            sum += (mean - f64::from(widen(usual[component]))).abs();
        }
    }

    sum / (WIDTH * HEIGHT * 3) as f64
}

fn widen(component: u8) -> u8 {
    component << 2 | component >> 4
}

fn save(path: PathBuf, [width, height]: [usize; 2], pixels: &[[u8; 3]]) -> std::io::Result<()> {
    let mut bytes = format!("P6 {width} {height} 255\n").into_bytes();
    bytes.extend(pixels.as_flattened());
    fs::write(path, bytes)
}
