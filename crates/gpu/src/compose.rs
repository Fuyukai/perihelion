use perihelion_graphics::{Glitter, Mesh, Picture};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor, BindingResource,
    Buffer, CommandEncoder, Device, FragmentState, LoadOp, MultisampleState, Operations,
    PipelineCompilationOptions, PrimitiveState, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, StoreOp, TextureSampleType, TextureView, VertexState,
    include_wgsl,
};

use crate::{
    album::Print,
    bytes::Bytes,
    painter::{entry, layout_entry, pipeline_layout, texture_type, uniform_type},
    space::{COLOURS, Canvas},
};

/// Puts the flat parts of screens over their scenes.
pub struct Composer {
    layout: BindGroupLayout,
    /// Draws screens as the window shows them.
    whole: RenderPipeline,
    /// Draws them for an album.
    small: RenderPipeline,
}

/// Size of what a screen has for the settings.
pub const SETTINGS: u64 = 32 + 8 * 16 + 16 + MOST_ROWS as u64 * 4;

/// Rows that can have glitter.
const MOST_ROWS: usize = 20;

impl Composer {
    /// Prepares to draw screens, with a description of pictures in an album.
    pub fn new(device: &Device, prints: &BindGroupLayout) -> Self {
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
        let pipelines = pipeline_layout(device, &[&layout, prints]);
        let pipeline = |fragment| {
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&pipelines),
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
                    entry_point: Some(fragment),
                    compilation_options: PipelineCompilationOptions::default(),
                    targets: &[Some(COLOURS.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };

        Self {
            whole: pipeline("compose"),
            small: pipeline("keep"),
            layout,
        }
    }

    /// Collects what the shaders read, of which the last are the panes and the sprites of glitter.
    pub fn bind(
        &self,
        device: &Device,
        settings: &Buffer,
        canvas: &Canvas,
        [panes, looks]: [&TextureView; 2],
    ) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("screen"),
            layout: &self.layout,
            entries: &[
                entry(0, settings.as_entire_binding()),
                entry(1, BindingResource::TextureView(&canvas.colours)),
                entry(2, BindingResource::TextureView(&canvas.marks)),
                entry(3, BindingResource::TextureView(panes)),
                entry(4, BindingResource::TextureView(looks)),
            ],
        })
    }

    /// Draws a screen, with glitter on an earlier picture if it has any.
    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        bindings: &BindGroup,
        earlier: &Print,
    ) {
        compose(encoder, &self.whole, target, bindings, earlier);
    }

    /// Draws a screen for an album.
    pub fn keep(
        &self,
        encoder: &mut CommandEncoder,
        bindings: &BindGroup,
        [target, earlier]: [&Print; 2],
    ) {
        compose(encoder, &self.small, &target.view, bindings, earlier);
    }
}

fn compose(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    target: &TextureView,
    bindings: &BindGroup,
    earlier: &Print,
) {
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
    pass.set_bind_group(1, &earlier.bindings, &[]);
    pass.set_pipeline(pipeline);
    pass.draw(0..3, 0..1);
}

/// Returns the settings of a screen as the shaders read them.
pub fn settings_bytes(
    picture: &Picture,
    mesh: Option<&Mesh>,
    glitter: Option<&Glitter>,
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

    let starts = glitter.map_or(&[][..], |glitter| &glitter.starts);
    let starts = &starts[..starts.len().min(MOST_ROWS)];
    let first_row = starts.first().map_or(0, |[_, y]| *y);
    let mut columns = [0; MOST_ROWS];
    for (column, [x, _]) in columns.iter_mut().zip(starts) {
        *column = x.cast_unsigned();
    }
    bytes.floats(
        &glitter
            .map_or([0; 2], |glitter| glitter.glow)
            .map(|glow| glow as f32),
    );
    bytes.whole(&[first_row.cast_unsigned(), starts.len() as u32]);
    bytes.whole(&columns);

    bytes.0
}
