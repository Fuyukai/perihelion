use perihelion_graphics::{Mesh, Picture};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor, BindingResource,
    Buffer, CommandEncoder, Device, FragmentState, LoadOp, MultisampleState, Operations,
    PipelineCompilationOptions, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, StoreOp, TextureSampleType, TextureView, VertexState,
    include_wgsl,
};

use crate::{
    bytes::Bytes,
    painter::{entry, layout_entry, pipeline_layout, texture_type, uniform_type},
    space::{COLOURS, Canvas},
};

/// Puts the flat parts of screens over their scenes.
pub struct Composer {
    layout: BindGroupLayout,
    pipeline: RenderPipeline,
}

impl Composer {
    pub fn new(device: &Device) -> Self {
        let whole = texture_type(TextureSampleType::Uint);
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("screen"),
            entries: &[
                layout_entry(0, uniform_type()),
                layout_entry(
                    1,
                    texture_type(TextureSampleType::Float { filterable: false }),
                ),
                layout_entry(2, whole),
                layout_entry(3, whole),
                layout_entry(4, whole),
            ],
        });

        let shader = device.create_shader_module(include_wgsl!("compose.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("compose"),
            layout: Some(&pipeline_layout(device, &layout)),
            vertex: VertexState {
                module: &shader,
                entry_point: Some("cover_screen"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("compose"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(COLOURS.into())],
            }),
            multiview_mask: None,
            cache: None,
        });

        Self { layout, pipeline }
    }

    /// Collects what the shaders read, of which the last are the panes' fronts and backs.
    pub fn bind(
        &self,
        device: &Device,
        settings: &Buffer,
        canvas: &Canvas,
        [fronts, backs]: [&TextureView; 2],
    ) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("screen"),
            layout: &self.layout,
            entries: &[
                entry(0, settings.as_entire_binding()),
                entry(1, BindingResource::TextureView(&canvas.colours)),
                entry(2, BindingResource::TextureView(&canvas.marks)),
                entry(3, BindingResource::TextureView(fronts)),
                entry(4, BindingResource::TextureView(backs)),
            ],
        })
    }

    /// Draws a screen.
    pub fn draw(&self, encoder: &mut CommandEncoder, target: &TextureView, bindings: &BindGroup) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("screen"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(wgpu::Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, bindings, &[]);
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..1);
    }
}

/// Returns the settings of a screen as the shaders read them.
pub fn settings_bytes(
    picture: &Picture,
    mesh: Option<&Mesh>,
    [scale, points]: [u32; 2],
) -> Vec<u8> {
    let outlines = mesh.and_then(|mesh| mesh.backing.outlines);

    let mut bytes = Bytes::default();
    bytes.whole(&[
        scale,
        points,
        picture.scene_shift.cast_unsigned(),
        mesh.is_some().into(),
    ]);
    bytes.floats(&[
        picture.scene_fade.0 as f32 / 16.0,
        picture.whiteness as f32 / 16.0,
    ]);
    bytes.whole(&[outlines.is_some().into(), 0]);
    for colour in outlines.unwrap_or_default() {
        bytes.colour(colour, 0.0);
    }

    bytes.0
}
