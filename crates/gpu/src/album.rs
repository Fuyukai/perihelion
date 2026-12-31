use perihelion_graphics::{Keepsake, Relay};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor, BindingResource,
    Buffer, CommandEncoder, Device, FragmentState, LoadOp, MultisampleState, Operations,
    PipelineCompilationOptions, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, StoreOp, TextureFormat, TextureSampleType,
    TextureUsages, TextureView, VertexState, include_wgsl,
};

use crate::{
    Painter,
    painter::{entry, layout_entry, pipeline_layout, texture_type, uniform_type},
    screen::{ORIGINAL, TEXELS, texture, view},
    space::COLOURS,
};

/// Pictures that are kept of each screen. The oldest that is still needed is three steps old.
const COUNT: usize = 4;

/// Earlier pictures of both screens in the size of the original, from which later ones are made.
pub struct Album {
    prints: [[Print; COUNT]; 2],
}

/// A picture of a screen.
pub struct Print {
    number: Option<u32>,
    pub view: TextureView,
    pub bindings: BindGroup,
}

impl Album {
    /// Creates an album without pictures.
    pub fn new(painter: &Painter) -> Self {
        let device = &painter.device;
        let print = || {
            let usage = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
            let view = view(&texture(device, ORIGINAL, COLOURS, usage));
            let bindings = painter.relays.bind_print(device, &view);
            Print {
                number: None,
                view,
                bindings,
            }
        };

        Self {
            prints: std::array::from_fn(|_| std::array::from_fn(|_| print())),
        }
    }

    /// Returns a picture, or the last one before it if it was never drawn.
    pub(crate) fn find(&self, keepsake: Keepsake) -> Option<&Print> {
        self.prints[keepsake.layer]
            .iter()
            .filter(|print| print.number.is_some_and(|number| number <= keepsake.number))
            .max_by_key(|print| print.number)
    }

    /// Returns any picture.
    pub(crate) const fn any(&self) -> &Print {
        &self.prints[0][0]
    }

    /// Makes room for a new picture, unless it is there already.
    ///
    /// Returns where it goes, and another one that stays: the source of the new one, if it has any.
    pub(crate) fn add(
        &mut self,
        keepsake: Keepsake,
        source: Option<Keepsake>,
    ) -> Option<[&Print; 2]> {
        let source = source.and_then(|source| self.find(source)?.number);
        let prints = &mut self.prints[keepsake.layer];
        let number = Some(keepsake.number);
        if prints.iter().any(|print| print.number == number) {
            return None;
        }

        // The numbers of pictures only grow, and no number comes before all others.
        prints.sort_by_key(|print| (source.is_some() && print.number == source, print.number));
        prints[0].number = number;
        Some([&prints[0], &prints[COUNT - 1]])
    }
}

/// Copies earlier pictures into textures.
pub struct RelayPainter {
    /// Describes a picture in an album.
    pub prints: BindGroupLayout,
    settings: BindGroupLayout,
    pipeline: RenderPipeline,
}

impl RelayPainter {
    pub fn new(device: &Device) -> Self {
        let layout = |label, ty| {
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &[layout_entry(0, ty)],
            })
        };
        let colours = TextureSampleType::Float { filterable: false };
        let prints = layout("print", texture_type(colours));
        let settings = layout("relay", uniform_type());

        let shader = device.create_shader_module(include_wgsl!("relay.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("relay"),
            layout: Some(&pipeline_layout(device, &[&prints, &settings])),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("cover_texels"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("copy"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(TextureFormat::R8Uint.into())],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self {
            prints,
            settings,
            pipeline,
        }
    }

    fn bind_print(&self, device: &Device, print: &TextureView) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("print"),
            layout: &self.prints,
            entries: &[entry(0, BindingResource::TextureView(print))],
        })
    }

    /// Collects what the shaders read, which is where the texture starts.
    pub fn bind(&self, device: &Device, settings: &Buffer) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("relay"),
            layout: &self.settings,
            entries: &[entry(0, settings.as_entire_binding())],
        })
    }

    /// Copies a picture into the memory for textures.
    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        texels: &TextureView,
        relay: Relay,
        print: &Print,
        settings: &BindGroup,
    ) {
        /// Bytes of the texture.
        const EXTENT: u32 = 64 * 48 * 2;

        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("relay"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: texels,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        let [width, height] = TEXELS;
        let start = relay.texels as u32;
        let first = start / width;
        let end = (start + EXTENT).div_ceil(width).min(height);

        pass.set_scissor_rect(0, first, width, end - first);
        pass.set_bind_group(0, &print.bindings, &[]);
        pass.set_bind_group(1, settings, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..1);
    }
}
