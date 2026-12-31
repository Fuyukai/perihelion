use perihelion_graphics::{Mesh, Picture, WIDTH};
use wgpu::{
    BindGroupEntry, BindGroupLayout, BindGroupLayoutEntry, BindingResource, BindingType,
    BufferBindingType, CommandBuffer, CommandEncoderDescriptor, Device, PipelineLayout,
    PipelineLayoutDescriptor, Queue, ShaderStages, TextureSampleType, TextureViewDimension,
};

use crate::{Screen, compose::Composer, screen::MOST_POINTS, space::SpacePainter};

/// Draws screens with a graphics card.
pub struct Painter {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) space: SpacePainter,
    pub(crate) composer: Composer,
}

impl Painter {
    /// Prepares a graphics card.
    pub fn new(device: Device, queue: Queue) -> Self {
        Self {
            space: SpacePainter::new(&device),
            composer: Composer::new(&device),
            device,
            queue,
        }
    }

    /// Returns the most pixels that can be along each side of one of the original.
    pub fn largest_scale(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d / (WIDTH as u32 * MOST_POINTS)
    }

    /// Prepares to draw pictures on screens, each over a scene in three dimensions if there is one.
    pub fn prepare<'part>(
        &self,
        parts: impl IntoIterator<Item = (&'part mut Screen, Option<&'part Mesh>, &'part Picture)>,
    ) -> CommandBuffer {
        let mut encoder = self
            .device
            .create_command_encoder(&CommandEncoderDescriptor::default());
        for (screen, mesh, picture) in parts {
            screen.load(self, mesh, picture);
            screen.draw(self, &mut encoder, mesh);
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

/// Describes a pipeline whose shaders read a single group.
pub fn pipeline_layout(device: &Device, group: &BindGroupLayout) -> PipelineLayout {
    device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(group)],
        immediate_size: 0,
    })
}
