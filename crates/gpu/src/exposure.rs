use std::sync::{Arc, OnceLock};

use wgpu::{
    Buffer, BufferAsyncError, BufferDescriptor, BufferUsages, COPY_BYTES_PER_ROW_ALIGNMENT,
    CommandEncoderDescriptor, Device, MapMode, PollType, TexelCopyBufferInfo,
    TexelCopyBufferLayout, Texture, TextureUsages,
};

use crate::{
    Painter, Screen,
    screen::{fill, texture},
    space::COLOURS,
};

/// Bytes of a pixel.
const PIXEL: u32 = 4;
/// How far a component of the test pattern may be off. Some browsers add a little noise, which nobody sees.
const TOLERANCE: u8 = 8;
/// Why a picture is of no use.
const SPOILED: &str = "it did not come back from the graphics card as it was drawn. \
    An extension or a setting of the browser against fingerprinting can cause this";

/// Pictures of screens on their way from the graphics card.
pub struct Exposure {
    device: Device,
    buffer: Buffer,
    /// Pixels in a row.
    width: u32,
    /// Bytes in a row, with what the graphics card needs at its end.
    stride: u32,
    arrived: Arc<OnceLock<Result<(), BufferAsyncError>>>,
}

impl Painter {
    /// Takes a picture of screens of the same size, each below the one before it.
    ///
    /// A test pattern comes after them, which shows whether pictures come back as they are.
    pub fn expose(&self, screens: &[&Screen]) -> Exposure {
        let size = screens.first().map(|screen| screen.view().texture().size());
        let size = size.unwrap_or_default();
        let stride = (size.width * PIXEL).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let length = u64::from(stride * size.height);
        let end = length * screens.len() as u64;
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: end + u64::from(COPY_BYTES_PER_ROW_ALIGNMENT),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        let mut copy = |texture: &Texture, offset, stride| {
            let target = TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            };
            encoder.copy_texture_to_buffer(texture.as_image_copy(), target, texture.size());
        };
        for (place, screen) in (0..).zip(screens) {
            copy(screen.view().texture(), length * place, stride);
        }
        copy(&self.test_card(), end, COPY_BYTES_PER_ROW_ALIGNMENT);
        self.queue.submit([encoder.finish()]);

        let arrived = Arc::new(OnceLock::new());
        let arrives = Arc::clone(&arrived);
        buffer.map_async(MapMode::Read, .., move |result| {
            let _ = arrives.set(result);
        });

        Exposure {
            device: self.device.clone(),
            buffer,
            width: size.width,
            stride,
            arrived,
        }
    }

    /// Creates a picture of the test pattern.
    fn test_card(&self) -> Texture {
        let size = [COPY_BYTES_PER_ROW_ALIGNMENT / PIXEL, 1];
        let usage = TextureUsages::COPY_SRC | TextureUsages::COPY_DST;
        let card = texture(&self.device, size, COLOURS, usage);
        fill(&self.queue, &card, &test_pattern());

        card
    }
}

impl Exposure {
    /// Returns the red, green, and blue of every pixel, row by row, once they have arrived.
    ///
    /// Fails if the pictures did not come back as they are.
    pub fn develop(&self) -> Option<Result<Vec<u8>, String>> {
        if let Err(problem) = self.device.poll(PollType::Poll) {
            return Some(Err(problem.to_string()));
        }
        if let Err(problem) = self.arrived.get()? {
            return Some(Err(problem.to_string()));
        }

        let bytes = match self.buffer.get_mapped_range(..) {
            Ok(bytes) => bytes,
            Err(problem) => return Some(Err(problem.to_string())),
        };
        let (pictures, test) = bytes.split_at(bytes.len() - COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let is_close = |(came, sent): (&u8, u8)| came.abs_diff(sent) <= TOLERANCE;
        if !test.iter().zip(test_pattern()).all(is_close) {
            return Some(Err(SPOILED.to_owned()));
        }

        let pixels = pictures
            .chunks_exact(self.stride as usize)
            .flat_map(|row| row.as_chunks::<4>().0.iter().take(self.width as usize))
            .flat_map(|[red, green, blue, _]| [*red, *green, *blue])
            .collect();
        Some(Ok(pixels))
    }

    /// Returns how many pixels a row has.
    pub const fn width(&self) -> u32 {
        self.width
    }
}

/// Returns the bytes of a row of opaque pixels, whose colours all differ.
fn test_pattern() -> [u8; COPY_BYTES_PER_ROW_ALIGNMENT as usize] {
    std::array::from_fn(|index| {
        let step = (index as u32 / PIXEL) as u8 * 4;
        match index as u32 % PIXEL {
            0 => step,
            1 => u8::MAX - step,
            2 => step ^ 0x80,
            _ => u8::MAX,
        }
    })
}
