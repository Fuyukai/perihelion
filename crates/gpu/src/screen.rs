use std::{ops::Range, sync::Arc};

use perihelion_graphics::{HEIGHT, Mesh, Picture, TextureMemory, WIDTH};
use wgpu::{
    BindGroup, Buffer, BufferDescriptor, BufferUsages, CommandEncoder, Device, Extent3d, Queue,
    TexelCopyBufferLayout, Texture, TextureDescriptor, TextureDimension, TextureFormat,
    TextureUsages, TextureView,
};

use crate::{
    Painter,
    bytes::pixel,
    compose,
    space::{self, COLOURS, Canvas, DEPTHS, MARKS},
};

/// The most points of a scene along each side of a pixel.
pub const MOST_POINTS: u32 = 2;

/// Size of the picture that holds the texels.
const TEXELS: [u32; 2] = [1024, 512];
/// Size of the picture that holds the palettes.
const PALETTES: [u32; 2] = [256, 256];
/// Size of a screen of the original.
const ORIGINAL: [u32; 2] = [WIDTH as u32, HEIGHT as u32];

/// A screen, and everything that is needed to draw it.
pub struct Screen {
    /// Pixels along each side of one of the original.
    scale: u32,
    /// Points of the scene along each side of a pixel.
    points: u32,
    view: TextureView,
    canvas: Canvas,

    texels: Texture,
    palettes: Texture,
    /// The textures that are loaded.
    memory: Option<Arc<TextureMemory>>,
    /// The flat parts that are loaded.
    flat: Option<Picture>,
    fronts: Texture,
    backs: Texture,

    corners: Buffer,
    order: Buffer,
    space_settings: Settings,
    settings: Settings,
    space_bindings: BindGroup,
    bindings: BindGroup,
}

impl Screen {
    /// Creates a black screen, with a number of pixels along each side of one of the original.
    ///
    /// Smooth edges take four times the work.
    pub fn new(painter: &Painter, scale: u32, is_smooth: bool) -> Self {
        let device = &painter.device;
        let points_per_side = if is_smooth { MOST_POINTS } else { 1 };
        let size = ORIGINAL.map(|side| side * scale);
        let points = size.map(|side| side * points_per_side);

        let picture = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        let view = view(&texture(
            device,
            size,
            COLOURS,
            picture | TextureUsages::COPY_SRC,
        ));
        let canvas = Canvas {
            colours: self::view(&texture(device, points, COLOURS, picture)),
            marks: self::view(&texture(device, points, MARKS, picture)),
            depths: self::view(&texture(
                device,
                points,
                DEPTHS,
                TextureUsages::RENDER_ATTACHMENT,
            )),
        };

        let loaded = TextureUsages::COPY_DST | TextureUsages::TEXTURE_BINDING;
        let texels = texture(device, TEXELS, TextureFormat::R8Uint, loaded);
        let palettes = texture(device, PALETTES, TextureFormat::R16Uint, loaded);
        let [fronts, backs] =
            [(); 2].map(|()| texture(device, ORIGINAL, TextureFormat::Rgba8Uint, loaded));

        let space_settings = Settings::new(device, 32 * 16 + 32 + 8 * 16);
        let settings = Settings::new(device, 32 + 8 * 16);
        let space_bindings = painter.space.bind(
            device,
            &space_settings.buffer,
            [&self::view(&texels), &self::view(&palettes)],
        );
        let bindings = painter.composer.bind(
            device,
            &settings.buffer,
            &canvas,
            [&self::view(&fronts), &self::view(&backs)],
        );

        Self {
            scale,
            points: points_per_side,
            view,
            canvas,
            texels,
            palettes,
            memory: None,
            flat: None,
            fronts,
            backs,
            corners: buffer(device, 1 << 16, BufferUsages::VERTEX),
            order: buffer(device, 1 << 14, BufferUsages::INDEX),
            space_settings,
            settings,
            space_bindings,
            bindings,
        }
    }

    /// Returns the number of pixels along each side of one of the original.
    pub const fn scale(&self) -> u32 {
        self.scale
    }

    /// Tells whether the edges in scenes are smooth.
    pub const fn is_smooth(&self) -> bool {
        self.points > 1
    }

    /// Returns what was drawn last.
    pub const fn view(&self) -> &TextureView {
        &self.view
    }

    /// Hands everything that is drawn next to the graphics card.
    pub(crate) fn load(&mut self, painter: &Painter, mesh: Option<&Mesh>, picture: &Picture) {
        let queue = &painter.queue;
        if self.flat.as_ref() != Some(picture) {
            self.load_flat(queue, picture);
        }

        let settings = compose::settings_bytes(picture, mesh, [self.scale, self.points]);
        self.settings.load(queue, settings);

        let Some(mesh) = mesh else {
            return;
        };
        let is_loaded = |memory| Arc::ptr_eq(memory, &mesh.textures);
        if !self.memory.as_ref().is_some_and(is_loaded) {
            let old = self.memory.as_deref();
            let new = &mesh.textures;
            let texels = old.map(|old| &old.texels[..]);
            let palettes = old.map(|old| &old.palettes[..]);
            fill_changes(queue, &self.texels, texels, &new.texels);
            fill_changes(queue, &self.palettes, palettes, &new.palettes);
            self.memory = Some(Arc::clone(&mesh.textures));
        }

        for (buffer, usage, bytes) in [
            (
                &mut self.corners,
                BufferUsages::VERTEX,
                space::corner_bytes(mesh),
            ),
            (
                &mut self.order,
                BufferUsages::INDEX,
                space::order_bytes(mesh),
            ),
        ] {
            let size = bytes.len() as u64;
            if size > buffer.size() {
                *buffer = self::buffer(&painter.device, size.next_power_of_two(), usage);
            }
            queue.write_buffer(buffer, 0, &bytes);
        }
        let settings = space::settings_bytes(&mesh.backing);
        self.space_settings.load(queue, settings);
    }

    fn load_flat(&mut self, queue: &Queue, picture: &Picture) {
        let panes = picture.panes();
        let fronts = panes.iter().map(|pane| pixel(pane.front, pane.glow[0]));
        let backs = panes.iter().map(|pane| pixel(pane.back, pane.glow[1]));
        let [fronts, backs]: [Vec<_>; 2] = [fronts.collect(), backs.collect()];

        fill(queue, &self.fronts, fronts.as_flattened());
        fill(queue, &self.backs, backs.as_flattened());
        self.flat = Some(picture.clone());
    }

    /// Draws what was loaded.
    pub(crate) fn draw(
        &self,
        painter: &Painter,
        encoder: &mut CommandEncoder,
        mesh: Option<&Mesh>,
    ) {
        if let Some(mesh) = mesh {
            let bindings = &self.space_bindings;
            painter.space.draw(
                encoder,
                &self.canvas,
                mesh,
                [&self.corners, &self.order],
                bindings,
            );
        }
        painter.composer.draw(encoder, &self.view, &self.bindings);
    }
}

/// Settings for shaders, which are the same in most pictures.
struct Settings {
    buffer: Buffer,
    loaded: Vec<u8>,
}

impl Settings {
    fn new(device: &Device, size: u64) -> Self {
        Self {
            buffer: buffer(device, size, BufferUsages::UNIFORM),
            loaded: Vec::new(),
        }
    }

    fn load(&mut self, queue: &Queue, bytes: Vec<u8>) {
        if self.loaded != bytes {
            queue.write_buffer(&self.buffer, 0, &bytes);
            self.loaded = bytes;
        }
    }
}

pub(crate) fn texture(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn view(texture: &Texture) -> TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn buffer(device: &Device, size: u64, usage: BufferUsages) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Replaces a whole texture.
pub(crate) fn fill(queue: &Queue, texture: &Texture, bytes: &[u8]) {
    let row_size = bytes.len() / texture.height() as usize;
    fill_rows(queue, texture, 0, bytes, row_size);
}

/// Replaces the rows of a texture that differ from what it holds, if that is known.
fn fill_changes(queue: &Queue, texture: &Texture, old: Option<&[u8]>, new: &[u8]) {
    /// Rows that are the same between two changes, and are cheaper to replace than to leave out.
    const GAP: usize = 8;

    let Some(old) = old else {
        return fill(queue, texture, new);
    };

    let row_size = new.len() / texture.height() as usize;
    let rows = old.chunks(row_size).zip(new.chunks(row_size)).enumerate();
    let mut changes: Vec<Range<usize>> = Vec::new();
    for (row, _) in rows.filter(|(_, (old, new))| !is_same(old, new)) {
        match changes.last_mut() {
            Some(last) if row <= last.end + GAP => last.end = row + 1,
            _ => changes.push(row..row + 1),
        }
    }

    for rows in changes {
        let bytes = &new[rows.start * row_size..rows.end * row_size];
        fill_rows(queue, texture, rows.start as u32, bytes, row_size);
    }
}

/// Compares two rows of the same size, in large steps, which is much faster in WebAssembly.
fn is_same(old: &[u8], new: &[u8]) -> bool {
    let [(old, old_rest), (new, new_rest)] = [old, new].map(<[u8]>::as_chunks);
    let mut pairs = old.iter().zip(new);

    pairs.all(|(old, new)| u128::from_ne_bytes(*old) == u128::from_ne_bytes(*new))
        && old_rest == new_rest
}

/// Replaces some rows of a texture.
fn fill_rows(queue: &Queue, texture: &Texture, first: u32, bytes: &[u8], row_size: usize) {
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(row_size as u32),
        rows_per_image: None,
    };
    let mut place = texture.as_image_copy();
    place.origin.y = first;
    let size = Extent3d {
        height: (bytes.len() / row_size) as u32,
        ..texture.size()
    };
    queue.write_texture(place, bytes, layout, size);
}
