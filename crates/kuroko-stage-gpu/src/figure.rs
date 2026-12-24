//! Draws a model into a picture of its own.
//!
//! What only shows a part of others is drawn first, each mask into a picture
//! of one color; then what is put together before the whole; and the whole at
//! last.

use std::{collections::HashMap, ops::Range, sync::Arc};

use bytemuck::{Pod, Zeroable};
use kuroko_model::{Acting, Bounds, Drawing, Mixing, Model, Paint, Step, Vertex};
use kuroko_project::ModelState;
use nsh_gpu::wgpu;

use crate::{
    gpu::{Gpu, PICTURE},
    performer::Performer,
    scene,
    shelf::Texture,
};

/// How far a model may reach over the place it has at rest, on every side, as
/// a part of its height.
pub(crate) const MARGIN: f32 = 0.25;
/// Pictures grow in steps, for a slow zoom not to need a new one every time.
const STEP: u32 = 64;
const MASK: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
/// Every device can bind a buffer at multiples of this.
const STRIDE: u64 = 256;

/// What draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Program {
    Mesh(Mixing),
    Group(Mixing),
    /// A part of a mask, and whether it shows what it is on.
    Shape(bool),
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Params {
    scale: [f32; 2],
    offset: [f32; 2],
    tint: [f32; 4],
    screen: [f32; 4],
    masked: f32,
    pictured: f32,
    rest: [f32; 2],
}

/// Where the colors of something are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Nothing,
    Texture(usize),
    Group(usize),
}

/// One thing to draw: its parameters are already noted.
#[derive(Debug)]
struct Draw {
    program: Program,
    params: u32,
    source: Source,
    mask: Option<usize>,
    /// The indices of a mesh; all of the picture without.
    indices: Option<Range<u32>>,
}

/// The programs that draw models.
pub(crate) struct Meshes {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    module: wgpu::ShaderModule,
    sampler: wgpu::Sampler,
    /// Stands in where there is no picture.
    blank: wgpu::TextureView,
    pipelines: HashMap<Program, wgpu::RenderPipeline>,
}

impl Meshes {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let picture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kuroko model"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                picture(2),
                picture(3),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kuroko model"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kuroko model"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/figure.wgsl").into()),
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kuroko model"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let mut meshes = Self {
            layout,
            pipeline_layout,
            module,
            sampler,
            blank: canvas(device, (1, 1), PICTURE),
            pipelines: HashMap::new(),
        };
        for program in [
            Program::Mesh(Mixing::Normal),
            Program::Mesh(Mixing::Multiply),
            Program::Shape(true),
        ] {
            meshes.pipeline(device, program);
        }
        meshes
    }

    fn pipeline(&mut self, device: &wgpu::Device, program: Program) {
        if self.pipelines.contains_key(&program) {
            return;
        }
        let (vertex, fragment, format, blend) = match program {
            Program::Mesh(mixing) => ("mesh_corner", "mesh", PICTURE, blend(mixing)),
            Program::Group(mixing) => ("group_corner", "group", PICTURE, blend(mixing)),
            Program::Shape(shows) => {
                use wgpu::BlendFactor::{One, OneMinusSrcAlpha, Zero};
                let blend = both(if shows { One } else { Zero }, OneMinusSrcAlpha);
                ("mesh_corner", "shape", MASK, blend)
            }
        };
        let corners = wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2],
        };
        let meshed = !matches!(program, Program::Group(_));
        let buffers = [Some(corners)];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kuroko model"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: if meshed { &buffers } else { &[] },
            },
            primitive: wgpu::PrimitiveState {
                topology: match meshed {
                    true => wgpu::PrimitiveTopology::TriangleList,
                    false => wgpu::PrimitiveTopology::TriangleStrip,
                },
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some(fragment),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.insert(program, pipeline);
    }
}

/// The same factors for the colors and for the alpha.
fn both(src_factor: wgpu::BlendFactor, dst_factor: wgpu::BlendFactor) -> wgpu::BlendState {
    let component = wgpu::BlendComponent {
        src_factor,
        dst_factor,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: component,
        alpha: component,
    }
}

fn blend(mixing: Mixing) -> wgpu::BlendState {
    use wgpu::BlendFactor::{
        Dst, DstAlpha, One, OneMinusDst, OneMinusSrc, OneMinusSrcAlpha, SrcAlpha, Zero,
    };
    let over = both(One, OneMinusSrcAlpha);
    let colors = |state: wgpu::BlendState| wgpu::BlendState {
        alpha: over.alpha,
        ..state
    };
    match mixing {
        Mixing::Normal => over,
        Mixing::Multiply => both(Dst, OneMinusSrcAlpha),
        Mixing::Screen => both(One, OneMinusSrc),
        Mixing::Lighten => {
            let brighter = wgpu::BlendComponent {
                operation: wgpu::BlendOperation::Max,
                ..both(One, One).color
            };
            wgpu::BlendState {
                color: brighter,
                alpha: brighter,
            }
        }
        Mixing::Dodge => both(Dst, One),
        Mixing::LinearDodge => colors(both(One, OneMinusSrc)),
        Mixing::Add => colors(both(One, One)),
        Mixing::Subtract => {
            let mut less = both(OneMinusDst, One);
            less.color.operation = wgpu::BlendOperation::ReverseSubtract;
            colors(less)
        }
        Mixing::Exclusion => wgpu::BlendState {
            alpha: both(One, One).alpha,
            ..both(OneMinusDst, OneMinusSrc)
        },
        Mixing::Inverse => both(OneMinusDst, OneMinusSrcAlpha),
        Mixing::Keep => both(Zero, SrcAlpha),
        Mixing::Clip => both(DstAlpha, OneMinusSrcAlpha),
        Mixing::Cut => both(Zero, OneMinusSrcAlpha),
    }
}

/// A model on stage, and the picture it is drawn into.
pub(crate) struct Figure {
    file: String,
    model: Box<dyn Model>,
    performer: Performer,
    textures: Vec<Arc<Texture>>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    known: Vec<u32>,
    params: wgpu::Buffer,
    /// As large as the picture.
    masks: Vec<wgpu::TextureView>,
    groups: Vec<wgpu::TextureView>,
    picture: Option<Arc<Texture>>,
}

impl Figure {
    pub(crate) fn new(
        gpu: &Gpu,
        id: &str,
        file: &str,
        (model, textures): (Box<dyn Model>, Vec<Arc<Texture>>),
    ) -> Self {
        let buffer = |usage| buffer(&gpu.device, 1 << 12, usage);
        Self {
            file: file.to_owned(),
            model,
            performer: Performer::new(id),
            textures,
            vertices: buffer(wgpu::BufferUsages::VERTEX),
            indices: buffer(wgpu::BufferUsages::INDEX),
            known: Vec::new(),
            params: buffer(wgpu::BufferUsages::UNIFORM),
            masks: Vec::new(),
            groups: Vec::new(),
            picture: None,
        }
    }

    pub(crate) fn file(&self) -> &str {
        &self.file
    }

    /// Its width against its height, at rest.
    pub(crate) fn aspect(&self) -> f32 {
        let Bounds { width, height, .. } = self.model.about().bounds;
        width / height.max(1e-3)
    }

    /// The picture: the model with a margin around the place it has at rest.
    pub(crate) fn picture(&self) -> Option<Arc<Texture>> {
        self.picture.clone()
    }

    /// Has the model do what it does at this moment, and draws it `height`
    /// pixels high.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        meshes: &mut Meshes,
        encoder: &mut wgpu::CommandEncoder,
        state: &ModelState,
        acting: &scene::Acting,
        height: f32,
    ) {
        let about = self.model.about();
        let told = self.performer.play(state, about, acting);
        let Bounds {
            left,
            top,
            width: wide,
            height: high,
        } = about.bounds;
        let around = MARGIN * high;
        let (left, top) = (left - around, top - around);
        let (wide, high) = (wide + around * 2.0, high + around * 2.0);
        self.model.act(&Acting {
            motions: &told.motions,
            settings: &told.settings,
            skin: state.skin.as_deref(),
            passed: told.passed,
        });

        let largest = gpu.device.limits().max_texture_dimension_2d.min(4096);
        let height = height * (1.0 + 2.0 * MARGIN);
        let side = |length: f32| {
            let steps = (length.max(1.0) / STEP as f32).ceil() as u32;
            (steps * STEP).min(largest)
        };
        let size = (side(height * wide / high), side(height));
        let fits = |picture: &Arc<Texture>| (picture.width, picture.height) == size;
        if !self.picture.as_ref().is_some_and(fits) {
            let picture = gpu.canvas(size.0, size.1, PICTURE);
            self.picture = Some(Arc::new(picture));
            self.masks.clear();
            self.groups.clear();
        }
        let drawing = self.model.drawing();
        // From the model's measure to a picture whose middle is 0.
        let place = Params {
            scale: [2.0 / wide, -2.0 / high],
            offset: [-1.0 - left * 2.0 / wide, 1.0 + top * 2.0 / high],
            tint: [1.0; 4],
            screen: [0.0; 4],
            masked: 0.0,
            pictured: 1.0,
            rest: [0.0; 2],
        };
        let mut plan = Plan::default();
        plan.make(drawing, self.textures.len(), &place);
        for draw in plan.passes.iter().flat_map(|(_, draws)| draws) {
            meshes.pipeline(&gpu.device, draw.program);
        }
        while self.masks.len() < drawing.masks.len() {
            self.masks.push(canvas(&gpu.device, size, MASK));
        }
        while self.groups.len() + 1 < drawing.groups.len() {
            self.groups.push(canvas(&gpu.device, size, PICTURE));
        }

        let corners = bytemuck::cast_slice(&drawing.vertices);
        fill(gpu, &mut self.vertices, corners);
        if self.known != drawing.indices {
            self.known.clone_from(&drawing.indices);
            fill(gpu, &mut self.indices, bytemuck::cast_slice(&self.known));
        }
        fill(gpu, &mut self.params, &plan.noted);
        self.paint(gpu, meshes, encoder, &plan);
    }

    fn paint(&self, gpu: &Gpu, meshes: &Meshes, encoder: &mut wgpu::CommandEncoder, plan: &Plan) {
        let Some(picture) = &self.picture else { return };
        let mut bound: HashMap<_, wgpu::BindGroup> = HashMap::new();
        for draw in plan.passes.iter().flat_map(|(_, draws)| draws) {
            let key = (draw.source, draw.mask);
            bound.entry(key).or_insert_with(|| {
                let source = match draw.source {
                    Source::Nothing => &meshes.blank,
                    Source::Texture(at) => &self.textures[at].view,
                    Source::Group(at) => &self.groups[at],
                };
                let mask = draw.mask.map_or(&meshes.blank, |mask| &self.masks[mask]);
                let resources = [
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.params,
                        offset: 0,
                        size: wgpu::BufferSize::new(STRIDE),
                    }),
                    wgpu::BindingResource::Sampler(&meshes.sampler),
                    wgpu::BindingResource::TextureView(source),
                    wgpu::BindingResource::TextureView(mask),
                ];
                let entries = resources.into_iter().zip(0..);
                let entries: Vec<_> = entries
                    .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
                    .collect();
                gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &meshes.layout,
                    entries: &entries,
                })
            });
        }
        for (onto, draws) in &plan.passes {
            let (view, clear) = match *onto {
                Onto::Mask(mask, open) => {
                    let color = if open {
                        wgpu::Color::WHITE
                    } else {
                        wgpu::Color::TRANSPARENT
                    };
                    (&self.masks[mask], color)
                }
                Onto::Group(group) => (&self.groups[group], wgpu::Color::TRANSPARENT),
                Onto::Picture => (&picture.view, wgpu::Color::TRANSPARENT),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("kuroko model"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            for draw in draws {
                pass.set_pipeline(&meshes.pipelines[&draw.program]);
                pass.set_bind_group(0, &bound[&(draw.source, draw.mask)], &[draw.params]);
                match &draw.indices {
                    Some(indices) => pass.draw_indexed(indices.clone(), 0, 0..1),
                    None => pass.draw(0..4, 0..1),
                }
            }
        }
    }
}

/// What is drawn into.
#[derive(Debug, Clone, Copy)]
enum Onto {
    /// A mask, and whether it shows everything at first.
    Mask(usize, bool),
    Group(usize),
    Picture,
}

/// Everything there is to draw of a model, with its parameters.
#[derive(Debug, Default)]
struct Plan {
    passes: Vec<(Onto, Vec<Draw>)>,
    noted: Vec<u8>,
}

impl Plan {
    fn note(&mut self, params: &Params) -> u32 {
        let at = self.noted.len();
        self.noted.extend_from_slice(bytemuck::bytes_of(params));
        self.noted.resize(at + STRIDE as usize, 0);
        at as u32
    }

    fn make(&mut self, drawing: &Drawing, textures: usize, place: &Params) {
        for (at, mask) in drawing.masks.iter().enumerate() {
            let shapes = mask.shapes.iter().filter(|shape| !shape.indices.is_empty());
            let shapes = shapes.map(|shape| {
                let texture = shape.texture.filter(|&texture| texture < textures);
                let threshold = shape.threshold.unwrap_or(-1.0);
                let params = self.note(&Params {
                    screen: [0.0, 0.0, 0.0, threshold],
                    pictured: if texture.is_some() { 1.0 } else { 0.0 },
                    ..*place
                });
                Draw {
                    program: Program::Shape(shape.shows),
                    params,
                    source: texture.map_or(Source::Nothing, Source::Texture),
                    mask: None,
                    indices: Some(shape.indices.clone()),
                }
            });
            let shapes = shapes.collect();
            self.passes.push((Onto::Mask(at, mask.open), shapes));
        }
        let Some(last) = drawing.groups.len().checked_sub(1) else {
            self.passes.push((Onto::Picture, Vec::new()));
            return;
        };
        // What nobody sees is not put together either.
        let mut seen = vec![false; last + 1];
        seen[last] = true;
        for (at, group) in drawing.groups.iter().enumerate().rev() {
            let inside = group.steps.iter().filter(|_| seen[at]);
            let inside: Vec<_> = inside
                .filter_map(|step| match step {
                    Step::Group { group, .. } => Some(*group),
                    Step::Mesh(_) => None,
                })
                .collect();
            inside
                .into_iter()
                .filter(|&group| group < at)
                .for_each(|group| seen[group] = true);
        }
        for (at, group) in drawing.groups.iter().enumerate() {
            if !seen[at] {
                continue;
            }
            let mut draws = Vec::with_capacity(group.steps.len());
            for step in &group.steps {
                let paint = match step {
                    Step::Mesh(mesh) => &mesh.paint,
                    Step::Group { paint, .. } => paint,
                };
                let Paint {
                    mixing,
                    opacity,
                    tint: [red, green, blue],
                    screen: [r, g, b],
                    mask,
                } = *paint;
                let mask = mask.filter(|&mask| mask < drawing.masks.len());
                let params = Params {
                    tint: [red, green, blue, opacity],
                    screen: [r, g, b, 0.0],
                    masked: if mask.is_some() { 1.0 } else { 0.0 },
                    ..*place
                };
                let (program, source, indices) = match step {
                    Step::Mesh(mesh) if mesh.texture < textures && !mesh.indices.is_empty() => (
                        Program::Mesh(mixing),
                        Source::Texture(mesh.texture),
                        Some(mesh.indices.clone()),
                    ),
                    Step::Group { group, .. } if *group < at => {
                        (Program::Group(mixing), Source::Group(*group), None)
                    }
                    _ => continue,
                };
                draws.push(Draw {
                    program,
                    params: self.note(&params),
                    source,
                    mask,
                    indices,
                });
            }
            let onto = if at == last {
                Onto::Picture
            } else {
                Onto::Group(at)
            };
            self.passes.push((onto, draws));
        }
    }
}

fn buffer(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kuroko model"),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Fills a buffer, with a larger one in its place where it has to be.
fn fill(gpu: &Gpu, into: &mut wgpu::Buffer, bytes: &[u8]) {
    let size = bytes.len() as u64;
    if size > into.size() {
        let usage = into.usage();
        *into = buffer(&gpu.device, size.next_power_of_two(), usage);
    }
    gpu.queue.write_buffer(into, 0, bytes);
}

fn canvas(
    device: &wgpu::Device,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kuroko model"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}
