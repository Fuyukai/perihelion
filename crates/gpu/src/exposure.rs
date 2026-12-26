use std::sync::{Arc, OnceLock};

use wgpu::{
    Buffer, BufferAsyncError, BufferDescriptor, BufferUsages, COPY_BYTES_PER_ROW_ALIGNMENT,
    CommandEncoderDescriptor, Device, MapMode, PollType, TexelCopyBufferInfo,
    TexelCopyBufferLayout,
};

use crate::{Painter, Screen};

/// Bytes of a pixel.
const PIXEL: u32 = 4;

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
    pub fn expose(&self, screens: &[&Screen]) -> Exposure {
        let size = screens.first().map(|screen| screen.view().texture().size());
        let size = size.unwrap_or_default();
        let stride = (size.width * PIXEL).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let length = u64::from(stride * size.height);
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: length * screens.len() as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        for (place, screen) in (0..).zip(screens) {
            let target = TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: length * place,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            };
            let texture = screen.view().texture();
            encoder.copy_texture_to_buffer(texture.as_image_copy(), target, size);
        }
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
}

impl Exposure {
    /// Returns the red, green, and blue of every pixel, row by row, once they have arrived.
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
        let pixels = bytes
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
