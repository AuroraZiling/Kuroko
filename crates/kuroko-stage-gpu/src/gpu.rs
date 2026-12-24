//! The programs of the stage on one device, and drawing with them.

use std::{
    collections::HashMap,
    num::NonZeroU64,
    sync::{Arc, OnceLock},
};

use bytemuck::{Pod, Zeroable};
use kuroko_project::Offset;
use kuroko_vm::Blend;
use nsh_core::shader::Shader;
#[cfg(target_arch = "wasm32")]
use nsh_gpu::GpuWaker;
use nsh_gpu::wgpu;

use crate::shelf::{Pixels, Texture};

/// The format of pictures, and of what is put together from them.
pub(crate) const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The parameters of a program take less than this, and every device can bind
/// a buffer at its multiples.
const STRIDE: u64 = 256;

/// What draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Program {
    Backdrop,
    Sprite(Blend),
    Layer,
    Veil,
    Bend,
    Grade,
    Particles,
}

impl Program {
    /// Those that draw on the view.
    const STAGE: [Program; 10] = {
        use Program::*;
        [
            Backdrop,
            Sprite(Blend::Normal),
            Sprite(Blend::Add),
            Sprite(Blend::Multiply),
            Sprite(Blend::Screen),
            Layer,
            Veil,
            Bend,
            Grade,
            Particles,
        ]
    };

    /// Its source and its fragment function.
    fn parts(self) -> (&'static str, &'static str) {
        const FILM: &str = include_str!("shaders/film.wgsl");
        match self {
            Program::Backdrop => (include_str!("shaders/backdrop.wgsl"), "fragment"),
            Program::Sprite(_) => (include_str!("shaders/sprite.wgsl"), "fragment"),
            Program::Layer => (include_str!("shaders/layer.wgsl"), "fragment"),
            Program::Veil => (include_str!("shaders/veil.wgsl"), "fragment"),
            Program::Bend => (FILM, "bend"),
            Program::Grade => (FILM, "grade"),
            Program::Particles => (include_str!("shaders/particles.wgsl"), "fragment"),
        }
    }

    /// How it draws over what is there; `None` where nothing is.
    fn blend(self) -> Option<wgpu::BlendState> {
        use wgpu::{BlendComponent, BlendFactor, BlendOperation, BlendState};
        // Nobody becomes less transparent by light that falls on them.
        let light = |src_factor, dst_factor| BlendState {
            color: BlendComponent {
                src_factor,
                dst_factor,
                operation: BlendOperation::Add,
            },
            alpha: BlendComponent {
                src_factor: BlendFactor::Zero,
                dst_factor: BlendFactor::One,
                operation: BlendOperation::Add,
            },
        };
        match self {
            Program::Bend | Program::Grade => None,
            Program::Sprite(Blend::Add) => Some(light(BlendFactor::One, BlendFactor::One)),
            Program::Sprite(Blend::Multiply) => {
                Some(light(BlendFactor::Dst, BlendFactor::OneMinusSrcAlpha))
            }
            Program::Sprite(Blend::Screen) => {
                Some(light(BlendFactor::One, BlendFactor::OneMinusSrc))
            }
            _ => Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        }
    }
}

/// The parameters of [`Program::Backdrop`].
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct BackdropParams {
    pub(crate) place: [f32; 4],
    pub(crate) from_fit: [f32; 4],
    pub(crate) to_fit: [f32; 4],
    pub(crate) mask_fit: [f32; 4],
    pub(crate) progress: f32,
    pub(crate) passage: u32,
    pub(crate) view: [f32; 2],
    /// The middle of the view, and how far it is turned around it.
    pub(crate) pivot: [f32; 2],
    pub(crate) turn: [f32; 2],
}

/// The parameters of [`Program::Sprite`].
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct SpriteParams {
    pub(crate) place: [f32; 4],
    pub(crate) from_fit: [f32; 4],
    pub(crate) to_fit: [f32; 4],
    /// What each color is multiplied by, and the opacity.
    pub(crate) light: [f32; 4],
    pub(crate) pivot: [f32; 2],
    /// The cosine and the sine.
    pub(crate) turn: [f32; 2],
    pub(crate) view: [f32; 2],
    pub(crate) mix: f32,
    pub(crate) flip: f32,
}

/// The parameters of [`Program::Bend`] and [`Program::Grade`].
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct FilmParams {
    pub(crate) sepia: f32,
    pub(crate) blur: f32,
    pub(crate) vignette: f32,
    pub(crate) flash: f32,
    pub(crate) glitch: f32,
    pub(crate) time: f32,
    pub(crate) size: [f32; 2],
    pub(crate) alone: f32,
    pub(crate) rest: [f32; 3],
}

/// The parameters of [`Program::Particles`].
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(crate) struct ParticleParams {
    pub(crate) zoom: f32,
    pub(crate) time: f32,
    pub(crate) pan: [f32; 2],
    pub(crate) stage: [f32; 2],
    pub(crate) shake: [f32; 2],
    pub(crate) aspect: f32,
    pub(crate) pieces: f32,
    pub(crate) sway: f32,
    pub(crate) sway_rate: f32,
    pub(crate) drift: [f32; 2],
    pub(crate) speed: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) depth: [f32; 2],
    pub(crate) one: [f32; 4],
    pub(crate) other: [f32; 4],
    pub(crate) spin: f32,
    pub(crate) tumble: f32,
    pub(crate) glint: f32,
    pub(crate) glow: f32,
    pub(crate) shapes: [f32; 3],
    pub(crate) pictures: u32,
    pub(crate) look: u32,
    /// How far the camera turns the picture, in radians.
    pub(crate) roll: f32,
    pub(crate) rest: [u32; 2],
}

/// One use of a program: its parameters are already noted.
#[derive(Debug, Clone)]
pub(crate) struct Draw {
    pub(crate) program: Program,
    /// Where its parameters are.
    pub(crate) params: u32,
    pub(crate) pictures: [Option<Arc<Texture>>; 3],
    pub(crate) instances: u32,
}

/// What a program of the game's own reads.
#[derive(Debug, Clone, Default)]
pub(crate) struct Sources {
    /// What an effect is on.
    pub(crate) content: Option<Arc<Texture>>,
    /// What a transition leaves and comes to.
    pub(crate) from: Option<Arc<Texture>>,
    pub(crate) to: Option<Arc<Texture>>,
}

/// An effect that the graphics card was asked to take.
struct Asked {
    pipeline: wgpu::RenderPipeline,
    /// Its answer, once there is one.
    taken: Arc<OnceLock<bool>>,
}

/// The programs and what they share.
pub(crate) struct Gpu {
    pub(crate) device: wgpu::Device,
    pub(crate) queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    pipelines: HashMap<(Program, wgpu::TextureFormat), wgpu::RenderPipeline>,
    /// What the effects of games are drawn with, as NSH's shaders are.
    effect_layout: wgpu::BindGroupLayout,
    /// By the program's hash.
    effects: HashMap<(u64, wgpu::TextureFormat), Asked>,
    /// Calls for a picture once a browser has said more.
    #[cfg(target_arch = "wasm32")]
    waker: GpuWaker,
    /// Stands in where there is no picture: a clear one.
    blank: Texture,
    params: wgpu::Buffer,
    noted: Vec<u8>,
}

impl Gpu {
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        #[cfg(target_arch = "wasm32")] waker: GpuWaker,
    ) -> Self {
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
            label: Some("kuroko stage"),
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
                picture(4),
            ],
        });
        let block = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: None,
            },
            count: None,
        };
        let effect_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("kuroko effect"),
            entries: &[
                block(0),
                block(1),
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The stage, what is behind it, which nothing here has, and the
                // two pictures of a transition.
                picture(3),
                picture(4),
                picture(5),
                picture(6),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kuroko stage"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("kuroko stage"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let blank = texture(&device, 1, 1, 1, PICTURE).0;
        let params = params_buffer(&device, 64 * STRIDE);
        Self {
            device,
            queue,
            layout,
            pipeline_layout,
            sampler,
            pipelines: HashMap::new(),
            effect_layout,
            effects: HashMap::new(),
            #[cfg(target_arch = "wasm32")]
            waker,
            blank,
            params,
            noted: Vec::new(),
        }
    }

    /// Makes every program ready that draws into `format`, so that none is
    /// compiled in the middle of a scene.
    pub(crate) fn warm_up(&mut self, format: wgpu::TextureFormat) {
        self.pipeline(Program::Layer, PICTURE);
        for program in Program::STAGE {
            self.pipeline(program, format);
        }
    }

    fn pipeline(&mut self, program: Program, format: wgpu::TextureFormat) {
        if self.pipelines.contains_key(&(program, format)) {
            return;
        }
        let (source, fragment) = program.parts();
        let source = format!("{}{source}", include_str!("shaders/common.wgsl"));
        let label = format!("kuroko {program:?}");
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(&label),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
        let target = wgpu::ColorTargetState {
            format,
            blend: program.blend(),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let pipeline = self
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(&label),
                layout: Some(&self.pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            });
        self.pipelines.insert((program, format), pipeline);
    }

    /// Makes the effect of a game ready to draw into `format`, and says whether
    /// the graphics card takes it. A browser does not know at once.
    pub(crate) fn takes(&mut self, shader: &Shader, format: wgpu::TextureFormat) -> Option<bool> {
        let key = (shader.hash(), format);
        if let Some(asked) = self.effects.get(&key) {
            return asked.taken.get().copied();
        }
        let device = &self.device;
        // It was checked already, but the last word is the driver's.
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("kuroko effect"),
            source: wgpu::ShaderSource::Wgsl(shader.wgsl().into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("kuroko effect"),
            bind_group_layouts: &[Some(&self.effect_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("kuroko effect"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("nsh_vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("nsh_fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let taken = Arc::<OnceLock<bool>>::default();
        let hears = Arc::clone(&taken);
        // Closed here, before the next one is asked: they end in turn.
        let refused = scope.pop();
        let answer = async move {
            let refused = refused.await;
            if let Some(error) = &refused {
                log::error!("the graphics card refuses an effect: {error}");
            }
            let _ = hears.set(refused.is_none());
        };
        #[cfg(not(target_arch = "wasm32"))]
        pollster::block_on(answer);
        #[cfg(target_arch = "wasm32")]
        {
            let waker = self.waker.clone();
            wasm_bindgen_futures::spawn_local(async move {
                answer.await;
                waker.wake();
            });
        }
        let known = taken.get().copied();
        self.effects.insert(key, Asked { pipeline, taken });
        known
    }

    /// Draws into `target` with an effect or a transition that is ready. Its
    /// parameters are at `params`: NSH's own, and then the program's.
    pub(crate) fn effect(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (target, format): (&wgpu::TextureView, wgpu::TextureFormat),
        shader: &Shader,
        params: [u32; 2],
        sources: &Sources,
    ) {
        let Some(Asked { pipeline, .. }) = self.effects.get(&(shader.hash(), format)) else {
            return;
        };
        let block = || {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &self.params,
                offset: 0,
                size: NonZeroU64::new(STRIDE),
            })
        };
        let picture = |texture: &'_ Option<Arc<Texture>>| {
            let texture = texture.as_deref().unwrap_or(&self.blank);
            texture.view.clone()
        };
        let blank = self.blank.view.clone();
        let content = picture(&sources.content);
        let (from, to) = (picture(&sources.from), picture(&sources.to));
        let resources = [
            block(),
            block(),
            wgpu::BindingResource::Sampler(&self.sampler),
            wgpu::BindingResource::TextureView(&content),
            wgpu::BindingResource::TextureView(&blank),
            wgpu::BindingResource::TextureView(&from),
            wgpu::BindingResource::TextureView(&to),
        ];
        let entries: Vec<_> = resources
            .into_iter()
            .zip(0..)
            .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.effect_layout,
            entries: &entries,
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kuroko effect"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &params);
        pass.draw(0..3, 0..1);
    }

    /// Notes the parameters of a draw and returns where they are.
    pub(crate) fn note(&mut self, params: &impl Pod) -> u32 {
        let at = self.noted.len();
        self.noted.extend_from_slice(bytemuck::bytes_of(params));
        self.noted.resize(at + STRIDE as usize, 0);
        at as u32
    }

    /// Hands over what was noted. Nothing drawn since the last time may be
    /// unsubmitted, or it reads these.
    pub(crate) fn hand_over(&mut self) {
        if self.noted.len() as u64 > self.params.size() {
            let size = (self.noted.len() as u64).next_power_of_two();
            self.params = params_buffer(&self.device, size);
        }
        self.queue.write_buffer(&self.params, 0, &self.noted);
        self.noted.clear();
    }

    /// Draws `draws` into `target`, over `ground` or over what is there.
    pub(crate) fn pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (target, format): (&wgpu::TextureView, wgpu::TextureFormat),
        ground: Option<wgpu::Color>,
        draws: &[Draw],
    ) {
        for draw in draws {
            self.pipeline(draw.program, format);
        }
        let groups: Vec<_> = draws.iter().map(|draw| self.group(draw)).collect();
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("kuroko stage"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: ground.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for (draw, group) in draws.iter().zip(&groups) {
            pass.set_pipeline(&self.pipelines[&(draw.program, format)]);
            pass.set_bind_group(0, group, &[draw.params]);
            pass.draw(0..4, 0..draw.instances);
        }
    }

    fn group(&self, draw: &Draw) -> wgpu::BindGroup {
        let view = |i: usize| {
            let picture = draw.pictures[i].as_deref().unwrap_or(&self.blank);
            wgpu::BindingResource::TextureView(&picture.view)
        };
        let params = wgpu::BufferBinding {
            buffer: &self.params,
            offset: 0,
            size: NonZeroU64::new(STRIDE),
        };
        let resources = [
            wgpu::BindingResource::Buffer(params),
            wgpu::BindingResource::Sampler(&self.sampler),
            view(0),
            view(1),
            view(2),
        ];
        let entries: Vec<_> = resources
            .into_iter()
            .zip(0..)
            .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        })
    }

    /// Something to draw into and then to draw with.
    pub(crate) fn canvas(&self, width: u32, height: u32, format: wgpu::TextureFormat) -> Texture {
        texture(&self.device, width, height, 1, format).0
    }

    /// Brings a picture to the graphics card, with the smaller ones it is
    /// drawn from when it is far away.
    pub(crate) fn upload(&mut self, pixels: &Pixels) -> Texture {
        let (width, height) = (pixels.width, pixels.height);
        let (mut picture, whole) = self.halved(width, height);
        picture.drawn = pixels.drawn;
        #[cfg(target_arch = "wasm32")]
        if let Some(bitmap) = &pixels.bitmap {
            self.queue.copy_external_image_to_texture(
                &wgpu::CopyExternalImageSourceInfo {
                    source: wgpu::ExternalImageSource::ImageBitmap(bitmap.clone()),
                    origin: wgpu::Origin2d::ZERO,
                    flip_y: false,
                },
                wgpu::CopyExternalImageDestInfo {
                    texture: &whole,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                    color_space: wgpu::PredefinedColorSpace::Srgb,
                    premultiplied_alpha: true,
                },
                whole.size(),
            );
            bitmap.close();
            self.halve(&whole);
            return picture;
        }
        self.queue.write_texture(
            whole.as_image_copy(),
            &pixels.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.halve(&whole);
        picture
    }

    /// Puts pictures over each other into one, from the bottom up: each as large
    /// as it fits with its foot on the lower edge, or with its left and top
    /// where it says, as large against the lowest as it was drawn.
    pub(crate) fn stack(&mut self, layers: &[(Arc<Texture>, Offset)]) -> Option<Texture> {
        debug_assert!(self.noted.is_empty(), "a picture is being noted");
        let (width, height) = layers.first().map(|(base, _)| (base.width, base.height))?;
        let (wide, high) = layers.first().map(|(base, _)| base.drawn)?;
        let (wide, high) = (wide.max(1) as f32, high.max(1) as f32);
        let (picture, whole) = self.halved(width, height);
        let shape = width as f32 / height as f32;
        let draws: Vec<_> = layers
            .iter()
            .map(|(layer, offset)| {
                let place = if let Some((x, y)) = offset {
                    let (width, height) = layer.drawn;
                    let part = |length: f32, whole: f32| length / whole;
                    [
                        part(*x as f32, wide),
                        part(*y as f32, high),
                        part(width as f32, wide),
                        part(height as f32, high),
                    ]
                } else {
                    let wide = (layer.aspect() / shape).min(1.0);
                    let high = (shape / layer.aspect()).min(1.0);
                    [(1.0 - wide) / 2.0, 1.0 - high, wide, high]
                };
                Draw {
                    program: Program::Layer,
                    params: self.note(&place),
                    pictures: [Some(Arc::clone(layer)), None, None],
                    instances: 1,
                }
            })
            .collect();
        self.hand_over();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let view = level(&whole, 0);
        let clear = Some(wgpu::Color::TRANSPARENT);
        self.pass(&mut encoder, (&view, PICTURE), clear, &draws);
        self.queue.submit([encoder.finish()]);
        self.halve(&whole);
        Some(picture)
    }

    fn halved(&self, width: u32, height: u32) -> (Texture, wgpu::Texture) {
        let levels = width.max(height).max(1).ilog2() + 1;
        texture(&self.device, width, height, levels, PICTURE)
    }

    /// Fills the smaller ones of `whole`, each from the one before.
    fn halve(&mut self, whole: &wgpu::Texture) {
        let params = self.note(&[0.0_f32, 0.0, 1.0, 1.0]);
        self.hand_over();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for small in 1..whole.mip_level_count() {
            let larger = Texture {
                view: level(whole, small - 1),
                width: 1,
                height: 1,
                drawn: (1, 1),
                bytes: 0,
            };
            let draw = Draw {
                program: Program::Layer,
                params,
                pictures: [Some(Arc::new(larger)), None, None],
                instances: 1,
            };
            let target = level(whole, small);
            let clear = Some(wgpu::Color::TRANSPARENT);
            self.pass(&mut encoder, (&target, PICTURE), clear, &[draw]);
        }
        self.queue.submit([encoder.finish()]);
    }
}

fn level(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

fn params_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("kuroko stage"),
        size,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn texture(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    levels: u32,
    format: wgpu::TextureFormat,
) -> (Texture, wgpu::Texture) {
    let (width, height) = (width.max(1), height.max(1));
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kuroko picture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let bytes = u64::from(width) * u64::from(height) * 4;
    let picture = Texture {
        view: texture.create_view(&Default::default()),
        width,
        height,
        drawn: (width, height),
        // The smaller ones take a third of the whole.
        bytes: if levels > 1 { bytes * 4 / 3 } else { bytes },
    };
    (picture, texture)
}
