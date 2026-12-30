use perihelion_graphics::{Backing, Fog, Mesh};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupLayout, BindGroupLayoutDescriptor, BlendComponent,
    BlendState, Color, ColorTargetState, ColorWrites, CommandEncoder, CompareFunction,
    DepthBiasState, DepthStencilState, Device, FragmentState, IndexFormat, LoadOp,
    MultisampleState, Operations, PipelineCompilationOptions, PipelineLayout, PrimitiveState,
    RenderPass, RenderPassColorAttachment, RenderPassDepthStencilAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, ShaderModule, StencilFaceState, StencilOperation,
    StencilState, StoreOp, TextureFormat, TextureSampleType, TextureView, VertexAttribute,
    VertexBufferLayout, VertexState, VertexStepMode, include_wgsl, vertex_attr_array,
};

use crate::{
    bytes::Bytes,
    painter::{entry, layout_entry, pipeline_layout, texture_type, uniform_type},
};

pub const COLOURS: TextureFormat = TextureFormat::Rgba8Unorm;
pub const MARKS: TextureFormat = TextureFormat::R32Uint;
pub const DEPTHS: TextureFormat = TextureFormat::Depth24PlusStencil8;

/// Group and depth of what lies behind all polygons.
const NOTHING: u32 = 0x3fff_ffff;

/// Size of a corner in a buffer.
const CORNER_SIZE: u64 = 48;
const CORNER: [VertexAttribute; 4] =
    vertex_attr_array![0 => Float32x4, 1 => Float32x3, 2 => Float32x2, 3 => Uint32x3];

/// The pictures that a scene is drawn on.
pub struct Canvas {
    pub colours: TextureView,
    /// Group and depth of the opaque polygons.
    pub marks: TextureView,
    pub depths: TextureView,
}

/// Draws scenes in three dimensions.
pub struct SpacePainter {
    layout: BindGroupLayout,
    /// Draws opaque polygons with marks, from which the lines around them are found.
    marked: RenderPipeline,
    /// Draws opaque polygons without marks.
    plain: RenderPipeline,
    opaque_points: RenderPipeline,
    /// Draws veils that do not change the depth, and those that do.
    veils: [RenderPipeline; 2],
}

impl SpacePainter {
    pub fn new(device: &Device) -> Self {
        let whole = texture_type(TextureSampleType::Uint);
        let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &[
                layout_entry(0, uniform_type()),
                layout_entry(1, whole),
                layout_entry(2, whole),
            ],
        });

        let shader = device.create_shader_module(include_wgsl!("space.wgsl"));
        let recipe = Recipe {
            device,
            layout: pipeline_layout(device, &layout),
            shader,
        };
        let colours = |blend| {
            Some(ColorTargetState {
                format: COLOURS,
                blend,
                write_mask: ColorWrites::ALL,
            })
        };
        let marks = Some(ColorTargetState {
            format: MARKS,
            blend: None,
            write_mask: ColorWrites::ALL,
        });
        let over = Some(BlendState {
            color: BlendComponent::OVER,
            alpha: BlendComponent::OVER,
        });

        // Something opaque makes room for another veil of any group.
        let clears = [CompareFunction::Always, CompareFunction::Always];
        let is_new = [CompareFunction::NotEqual, CompareFunction::NotEqual];
        Self {
            marked: recipe.pipeline("draw_opaque", &[colours(None), marks], clears, true),
            plain: recipe.pipeline("draw_plain", &[colours(None)], clears, true),
            opaque_points: recipe.pipeline("draw_opaque_points", &[colours(None)], clears, true),
            veils: [false, true]
                .map(|depth| recipe.pipeline("draw_veil", &[colours(over)], is_new, depth)),
            layout,
        }
    }

    /// Collects what the shaders read, of which the first is a buffer for settings.
    pub fn bind(
        &self,
        device: &Device,
        settings: &wgpu::Buffer,
        [texels, palettes]: [&TextureView; 2],
    ) -> BindGroup {
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("scene"),
            layout: &self.layout,
            entries: &[
                entry(0, settings.as_entire_binding()),
                entry(1, wgpu::BindingResource::TextureView(texels)),
                entry(2, wgpu::BindingResource::TextureView(palettes)),
            ],
        })
    }

    /// Draws a mesh, whose corners and their order are in buffers.
    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        canvas: &Canvas,
        mesh: &Mesh,
        [corners, order]: [&wgpu::Buffer; 2],
        bindings: &BindGroup,
    ) {
        let clear = LoadOp::Clear(backdrop(&mesh.backing));
        let mut pass = if mesh.backing.outlines.is_some() {
            self.draw_marked(encoder, canvas, mesh, [corners, order], bindings, clear);
            if mesh.veils.is_empty() {
                return;
            }

            begin(encoder, canvas, LoadOp::Load, (LoadOp::Load, LoadOp::Load))
        } else {
            begin(
                encoder,
                canvas,
                clear,
                (LoadOp::Clear(1.0), LoadOp::Clear(0)),
            )
        };
        set_up(&mut pass, [corners, order], bindings);
        if mesh.backing.outlines.is_none() {
            pass.set_pipeline(&self.plain);
            pass.draw_indexed(0..mesh.opaque, 0, 0..1);
        }

        for veil in &mesh.veils {
            if veil.has_opaque_points {
                pass.set_stencil_reference(0);
                pass.set_pipeline(&self.opaque_points);
                pass.draw_indexed(veil.corners.clone(), 0, 0..1);
            }

            // Zero stands for no veil at all.
            pass.set_stencil_reference(u32::from(veil.group) + 1);
            pass.set_pipeline(&self.veils[usize::from(veil.sets_depth)]);
            pass.draw_indexed(veil.corners.clone(), 0, 0..1);
        }
    }

    /// Draws the opaque polygons of a mesh, together with their marks.
    fn draw_marked(
        &self,
        encoder: &mut CommandEncoder,
        canvas: &Canvas,
        mesh: &Mesh,
        buffers: [&wgpu::Buffer; 2],
        bindings: &BindGroup,
        clear: LoadOp<Color>,
    ) {
        let nothing = Color {
            r: f64::from(NOTHING),
            ..Color::TRANSPARENT
        };
        let store = if mesh.veils.is_empty() {
            StoreOp::Discard
        } else {
            StoreOp::Store
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[
                Some(attachment(&canvas.colours, clear)),
                Some(attachment(&canvas.marks, LoadOp::Clear(nothing))),
            ],
            depth_stencil_attachment: Some(depths(
                canvas,
                LoadOp::Clear(1.0),
                LoadOp::Clear(0),
                store,
            )),
            ..Default::default()
        });
        set_up(&mut pass, buffers, bindings);
        pass.set_pipeline(&self.marked);
        pass.draw_indexed(0..mesh.opaque, 0, 0..1);
    }
}

/// Starts to draw a scene without marks. Its depths are not needed afterwards.
fn begin<'encoder>(
    encoder: &'encoder mut CommandEncoder,
    canvas: &Canvas,
    colours: LoadOp<Color>,
    (depth, stencil): (LoadOp<f32>, LoadOp<u32>),
) -> RenderPass<'encoder> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(attachment(&canvas.colours, colours))],
        depth_stencil_attachment: Some(depths(canvas, depth, stencil, StoreOp::Discard)),
        ..Default::default()
    })
}

/// Hands corners, their order, and what the shaders read to a pass.
fn set_up(pass: &mut RenderPass<'_>, [corners, order]: [&wgpu::Buffer; 2], bindings: &BindGroup) {
    pass.set_bind_group(0, bindings, &[]);
    pass.set_vertex_buffer(0, corners.slice(..));
    pass.set_index_buffer(order.slice(..), IndexFormat::Uint32);
}

/// What all pipelines for scenes have in common.
struct Recipe<'device> {
    device: &'device Device,
    layout: PipelineLayout,
    shader: ShaderModule,
}

impl Recipe<'_> {
    /// Creates a pipeline that draws in front of what is there, where the stencil agrees.
    fn pipeline(
        &self,
        fragment: &str,
        targets: &[Option<ColorTargetState>],
        [front, back]: [CompareFunction; 2],
        sets_depth: bool,
    ) -> RenderPipeline {
        let face = |compare| StencilFaceState {
            compare,
            fail_op: StencilOperation::Keep,
            depth_fail_op: StencilOperation::Keep,
            pass_op: StencilOperation::Replace,
        };

        self.device
            .create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&self.layout),
                vertex: VertexState {
                    module: &self.shader,
                    entry_point: Some("place_corner"),
                    compilation_options: PipelineCompilationOptions::default(),
                    buffers: &[Some(VertexBufferLayout {
                        array_stride: CORNER_SIZE,
                        step_mode: VertexStepMode::Vertex,
                        attributes: &CORNER,
                    })],
                },
                primitive: PrimitiveState::default(),
                depth_stencil: Some(DepthStencilState {
                    format: DEPTHS,
                    depth_write_enabled: Some(sets_depth),
                    depth_compare: Some(CompareFunction::Less),
                    stencil: StencilState {
                        front: face(front),
                        back: face(back),
                        read_mask: 0xff,
                        write_mask: 0xff,
                    },
                    bias: DepthBiasState::default(),
                }),
                multisample: MultisampleState::default(),
                fragment: Some(FragmentState {
                    module: &self.shader,
                    entry_point: Some(fragment),
                    compilation_options: PipelineCompilationOptions::default(),
                    targets,
                }),
                multiview_mask: None,
                cache: None,
            })
    }
}

/// Returns the corners of a mesh as the shaders read them.
pub fn corner_bytes(mesh: &Mesh) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(mesh.corners.len() * CORNER_SIZE as usize);
    for corner in &mesh.corners {
        let [x, y, z, w] = corner.place.map(f32::to_bits);
        let [red, green, blue] = corner.shade.map(f32::to_bits);
        let [across, down] = corner.texture.map(f32::to_bits);
        let look = [corner.attributes, corner.picture, corner.palette];
        let words = [
            x, y, z, w, red, green, blue, across, down, look[0], look[1], look[2],
        ];
        bytes.extend_from_slice(words.map(u32::to_le_bytes).as_flattened());
    }

    bytes
}

/// Returns the order of the corners of a mesh as the graphics card reads it.
pub fn order_bytes(mesh: &Mesh) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(mesh.order.len() * size_of::<u32>());
    for number in &mesh.order {
        bytes.extend_from_slice(&number.to_le_bytes());
    }

    bytes
}

/// Returns the settings of a scene as the shaders read them.
pub fn settings_bytes(backing: &Backing) -> Vec<u8> {
    let mut bytes = Bytes::default();
    for colour in backing.highlights {
        bytes.colour(colour, 0.0);
    }

    let none = Fog {
        colour: 0,
        alpha: 0,
        start: 0,
        halvings: 0,
        densities: [0; 32],
    };
    let fog = backing.fog.unwrap_or(none);
    bytes.colour(fog.colour, f32::from(fog.alpha) / 31.0);
    bytes.whole(&[
        fog.start.max(0).cast_unsigned(),
        fog.halvings,
        backing.fog.is_some().into(),
        0,
    ]);
    bytes.whole(&fog.densities.map(u32::from));

    bytes.0
}

/// Returns the colour that a scene starts with.
fn backdrop(backing: &Backing) -> Color {
    if backing.alpha == 0 {
        return Color::TRANSPARENT;
    }

    let [r, g, b] = [0, 5, 10].map(|shift| match backing.colour >> shift & 31 {
        0 => 0.0,
        part => f64::from(part * 2 + 1) / 63.0,
    });
    Color { r, g, b, a: 1.0 }
}

fn attachment(view: &TextureView, load: LoadOp<Color>) -> RenderPassColorAttachment<'_> {
    RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load,
            store: StoreOp::Store,
        },
    }
}

fn depths(
    canvas: &Canvas,
    depth: LoadOp<f32>,
    stencil: LoadOp<u32>,
    store: StoreOp,
) -> RenderPassDepthStencilAttachment<'_> {
    RenderPassDepthStencilAttachment {
        view: &canvas.depths,
        depth_ops: Some(Operations { load: depth, store }),
        stencil_ops: Some(Operations {
            load: stencil,
            store,
        }),
    }
}
