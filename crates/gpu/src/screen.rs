use std::sync::Arc;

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

/// Points of a scene along each side of a pixel, so that edges are smooth.
pub const POINTS: u32 = 2;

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
    space_settings: Buffer,
    settings: Buffer,
    space_bindings: BindGroup,
    bindings: BindGroup,
}

impl Screen {
    /// Creates a black screen, with a number of pixels along each side of one of the original.
    pub fn new(painter: &Painter, scale: u32) -> Self {
        let device = &painter.device;
        let size = ORIGINAL.map(|side| side * scale);
        let points = size.map(|side| side * POINTS);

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

        let space_settings = buffer(device, 32 * 16 + 32 + 8 * 16, BufferUsages::UNIFORM);
        let settings = buffer(device, 32 + 8 * 16, BufferUsages::UNIFORM);
        let space_bindings = painter.space.bind(
            device,
            &space_settings,
            [&self::view(&texels), &self::view(&palettes)],
        );
        let bindings = painter.composer.bind(
            device,
            &settings,
            &canvas,
            [&self::view(&fronts), &self::view(&backs)],
        );

        Self {
            scale,
            view,
            canvas,
            texels,
            palettes,
            memory: None,
            flat: None,
            fronts,
            backs,
            corners: buffer(device, 1 << 16, BufferUsages::VERTEX),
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

        let settings = compose::settings_bytes(picture, mesh, [self.scale, POINTS]);
        queue.write_buffer(&self.settings, 0, &settings);

        let Some(mesh) = mesh else {
            return;
        };
        let is_loaded = |memory| Arc::ptr_eq(memory, &mesh.textures);
        if !self.memory.as_ref().is_some_and(is_loaded) {
            fill(queue, &self.texels, &mesh.textures.texels);
            fill(queue, &self.palettes, &mesh.textures.palettes);
            self.memory = Some(Arc::clone(&mesh.textures));
        }

        let corners = space::corner_bytes(mesh);
        let size = corners.len() as u64;
        if size > self.corners.size() {
            let size = size.next_power_of_two();
            self.corners = buffer(&painter.device, size, BufferUsages::VERTEX);
        }
        queue.write_buffer(&self.corners, 0, &corners);
        let settings = space::settings_bytes(&mesh.backing);
        queue.write_buffer(&self.space_settings, 0, &settings);
    }

    fn load_flat(&mut self, queue: &Queue, picture: &Picture) {
        let panes = picture.panes();
        let fronts: Vec<_> = panes
            .iter()
            .flat_map(|pane| pixel(pane.front, pane.glow[0]))
            .collect();
        let backs: Vec<_> = panes
            .iter()
            .flat_map(|pane| pixel(pane.back, pane.glow[1]))
            .collect();

        fill(queue, &self.fronts, &fronts);
        fill(queue, &self.backs, &backs);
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
            painter
                .space
                .draw(encoder, &self.canvas, mesh, &self.corners, bindings);
        }
        painter.composer.draw(encoder, &self.view, &self.bindings);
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
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(bytes.len() as u32 / texture.height()),
        rows_per_image: None,
    };
    queue.write_texture(texture.as_image_copy(), bytes, layout, texture.size());
}
