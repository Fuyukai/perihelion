use perihelion_graphics::{Glitter, Keepsake, Mesh, Picture, WIDTH};
use wgpu::{
    BindGroupEntry, BindGroupLayout, BindGroupLayoutEntry, BindingResource, BindingType,
    BufferBindingType, CommandBuffer, CommandEncoderDescriptor, Device, PipelineLayout,
    PipelineLayoutDescriptor, Queue, ShaderStages, TextureSampleType, TextureViewDimension,
};

use crate::{
    Album, Screen, album::RelayPainter, compose::Composer, screen::MOST_POINTS, space::SpacePainter,
};

/// What a screen shows next.
#[derive(Clone, Copy)]
pub struct Part<'part> {
    /// The scene in three dimensions, if there is one.
    pub mesh: Option<&'part Mesh>,
    /// What lies over it.
    pub picture: &'part Picture,
    /// The glitter on it, if there is any.
    pub glitter: Option<&'part Glitter>,
    /// The name under which it goes into the album, if later pictures are made from it.
    pub keepsake: Option<Keepsake>,
}

/// Draws screens with a graphics card.
pub struct Painter {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) space: SpacePainter,
    pub(crate) composer: Composer,
    pub(crate) relays: RelayPainter,
}

impl Painter {
    /// Prepares a graphics card.
    pub fn new(device: Device, queue: Queue) -> Self {
        let relays = RelayPainter::new(&device);

        Self {
            space: SpacePainter::new(&device),
            composer: Composer::new(&device, &relays.prints),
            relays,
            device,
            queue,
        }
    }

    /// Returns the most pixels that can be along each side of one of the original.
    pub fn largest_scale(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d / (WIDTH as u32 * MOST_POINTS)
    }

    /// Prepares to draw screens. Those that others are made from come first.
    pub fn prepare<'part>(
        &self,
        album: &mut Album,
        parts: impl IntoIterator<Item = (&'part mut Screen, Part<'part>)>,
    ) -> CommandBuffer {
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        for (screen, part) in parts {
            screen.draw(self, album, &mut encoder, &part);
        }
        encoder.finish()
    }

    /// Draws what was prepared.
    pub fn submit(&self, commands: CommandBuffer) {
        self.queue.submit([commands]);
    }
}

/// Describes a texture whose points are read one by one.
pub fn texture_type(sample_type: TextureSampleType) -> BindingType {
    BindingType::Texture {
        sample_type,
        view_dimension: TextureViewDimension::D2,
        multisampled: false,
    }
}

/// Describes a buffer with settings.
pub fn uniform_type() -> BindingType {
    BindingType::Buffer {
        ty: BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

/// Describes something that fragment shaders read.
pub fn layout_entry(binding: u32, ty: BindingType) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::FRAGMENT,
        ty,
        count: None,
    }
}

/// Provides something that shaders read.
pub fn entry(binding: u32, resource: BindingResource<'_>) -> BindGroupEntry<'_> {
    BindGroupEntry { binding, resource }
}

/// Describes a pipeline whose shaders read some groups.
pub fn pipeline_layout(device: &Device, groups: &[&BindGroupLayout]) -> PipelineLayout {
    let groups: Vec<_> = groups.iter().map(|group| Some(*group)).collect();
    device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}
