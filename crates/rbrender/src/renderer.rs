//! wgpu renderer: one instanced quad pipeline for the whole playfield.
//!
//! Instances are either solid rounded rectangles (lane guides, borders, fallback notes) or textured
//! quads from an optional skin atlas. The skin is supplied by the player at runtime from a
//! directory **outside this repository** (an imported skin pack); the repository contains
//! only its own self-drawn art. Without a skin the renderer falls back to labelled geometry.
//!
//! The web build selects wgpu's WebGL2 backend because it is available in every current browser;
//! the same shader, pipeline layout and instance data serve the Android player with a Vulkan/GLES
//! surface. Platform shells create the [`wgpu::Instance`] and the [`wgpu::Surface`]; everything
//! after that is shared.

use std::cell::Cell;
use std::collections::HashMap;
use std::mem::size_of;

use bytemuck::{Pod, Zeroable};
use rbviewer_core::layout::{
    field_effect_rect_between_fit, playfield_rect_fit, view_transform_fit, Fit, PLAY_H, PLAY_W,
};
use rbviewer_core::Scene;

use crate::RenderInitError;

use wgpu::util::{DeviceExt, StagingBelt};

mod animation;
mod background;
mod background_cache;
mod damage;
mod diagnostics;
mod finish;
mod finish_burst;
mod finish_text;
mod gauges;
mod hit;
mod hold;
mod instance_buffer;
mod judgement;
mod lettering;
mod note_animation;
mod notes;
mod primitives;
mod ready;
mod reflec;
mod result;
pub use result::MovieSurface;
mod rings;
mod scene_instances;
mod score;
mod skin;
mod slide_hit;
mod switch;
use background_cache::{BackgroundCache, BackgroundMovie};
use diagnostics::{DiagnosticsHandle, FrameDiagnostics};
use instance_buffer::{pack_instances, GpuInstance, InstanceBuffer};
use primitives::clear_color;
use scene_instances::SceneInstanceBuilder;
use skin::{Skin, SkinManifest, Sprite};

const CLAMP_SPRITE_EDGES: u32 = 4096;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, PartialEq, Zeroable)]
struct Globals {
    scale: [f32; 2],
    offset: [f32; 2],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Instance {
    center: [f32; 2],
    half: [f32; 2],
    color: [f32; 4],
    radius: f32,
    uv_min: [f32; 2],
    uv_max: [f32; 2],
    flags: u32,
    rotation_sin: f32,
    rotation_cos: f32,
    // Projected atlas quads store their two numerator axes in half and the
    // rotation pair. These coefficients give the depth change along each axis.
    perspective: [f32; 2],
    animation_id: u32,
    animation_tick: i32,
}

const INSTANCE_ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x4, 1 => Uint32x4, 2 => Uint32x3
];

const INITIAL_INSTANCE_CAPACITY: usize = 2048;
const STAGING_CHUNK_SIZE: u64 = 128 * 1024;
const BATCH_BUFFER_SLOTS: usize = 8;
const INITIAL_BATCH_VERTEX_CAPACITY: usize = 16 * 1024;

/// One frame-coherent animation draw bucket: every instance of a role samples the same authored
/// subdraw group, so their transformed vertices can share one non-instanced draw.
struct BatchBucket {
    first: u32,
    vertices: Vec<crate::animation::Vertex>,
}

/// Which vertex buffer a coalesced ordinary-quad range reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QuadSource {
    /// The frame's original instance buffer, used when a draw range stands alone.
    Instances,
    /// The compact staging buffer that removes gaps left by folded animation instances.
    Staged,
}

/// One ordered unit of the playfield draw list. Ordinary quads keep their original ranges;
/// animation vertices are folded into frame-coherent buckets.
enum RenderOp {
    Quads {
        order: u32,
        source: QuadSource,
        ready: bool,
        start: u32,
        end: u32,
    },
    Batch {
        order: u32,
        rank: u32,
        role: u32,
        group: u16,
        blend: crate::animation::Blend,
        vertices: std::ops::Range<u32>,
    },
    Fallback {
        order: u32,
        rank: u32,
        role: u32,
        sampled: (usize, usize),
        start: u32,
        end: u32,
    },
}

impl RenderOp {
    fn key(&self) -> (u32, u32, u32, u16, u8) {
        match self {
            RenderOp::Quads { order, .. } => (*order, 0, 0, 0, 0),
            RenderOp::Batch {
                order,
                rank,
                group,
                blend,
                ..
            } => (*order, 1, *rank, *group, *blend as u8),
            RenderOp::Fallback { order, rank, .. } => (*order, 1, *rank, 0, 0),
        }
    }
}

#[derive(Default)]
struct BatchStats {
    draws: usize,
    vertices: usize,
    runs: usize,
    single_runs: usize,
    instances: usize,
}

/// Visual-style bundle handed to the scene instance builder every frame: the user's customize
/// choices that affect drawing but never judgement.
#[derive(Clone, Copy)]
pub(super) struct VisualStyle {
    pub frame_style: u32,
    pub object_scale: f32,
    pub caption_layout: Option<(f32, f32)>,
    pub multi_fx: MultiFx,
    /// Hit pack selection for the lower and upper playfields.
    pub alternate_hits: [bool; 2],
    pub lane_guide: bool,
    /// Draw the fixed touch-judgement zones (`Scene::judge_zones`).
    pub judge_area_overlay: bool,
    /// Simultaneous-press connecting beam color, `None` hides the beam entirely. The arcade
    /// draws no such beam — it is a project extension — so it is opt-in, defaulting to gold
    /// (the user-facing default; pink matches the original chain-link palette).
    pub beam_color: Option<[f32; 3]>,
}

/// Simultaneous-hit ring style (同時押しエフェクト): the arcade customize menu offers the flat
/// gold ring (スタンダード) and the radiating flare ring (クラシック).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MultiFx {
    Standard,
    Classic,
}

/// DANGER visibility state (/ / LAB_1014cce0).
///
/// The check callback switches to the show callback when the HARD life reaches 30% of the
/// maximum. The show callback ramps the `danger` layer in over 20 steps (with
/// 0..1) and keeps `danger_eff` at full alpha; the hide callback ramps both back to zero and
/// then returns to the check callback.
#[derive(Default)]
struct DangerState {
    visible: bool,
    hiding: bool,
    step: i32,
    last_tick: Option<i32>,
}

impl DangerState {
    /// Advance once per stage tick and return `(danger_alpha, effect_alpha)`.
    fn advance(&mut self, tick: i32, wanted: bool) -> (f32, f32) {
        if self.last_tick == Some(tick) {
            return self.alpha();
        }
        if self.last_tick.is_some_and(|last| tick < last) {
            // A new song rewinds the stage clock; drop the previous run's state.
            *self = DangerState::default();
        }
        self.last_tick = Some(tick);
        if wanted {
            if !self.visible || self.hiding {
                self.visible = true;
                self.hiding = false;
                self.step = 0;
            } else {
                self.step = (self.step + 1).min(20);
            }
        } else if self.visible {
            if !self.hiding {
                self.hiding = true;
                self.step = 0;
            } else if self.step + 1 >= 20 {
                self.visible = false;
                self.hiding = false;
                self.step = 0;
            } else {
                self.step += 1;
            }
        }
        self.alpha()
    }

    fn alpha(&self) -> (f32, f32) {
        if !self.visible {
            return (0.0, 0.0);
        }
        let ramp = (self.step as f32 / 20.0).clamp(0.0, 1.0);
        if self.hiding {
            (1.0 - ramp, 1.0 - ramp)
        } else {
            (ramp, 1.0)
        }
    }
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    animations: std::collections::BTreeMap<u32, animation::AnimationLayer>,
    hud_swing: crate::animation::HudSwing,
    /// `gmbase_01` body shake, used when the gauge rule is HARD.
    hard_hud_swing: crate::animation::HudSwing,
    /// The versus HP bar follows its own authored sample list inside `gmbase_01`.
    hard_bar_swing: crate::animation::HudSwing,
    /// Switch of the bigbang HUD shake: off keeps every HUD child at rest.
    bigbang_shake: bool,
    /// DANGER layer state (/ / ).
    danger: DangerState,
    preview: Option<result::PreviewLayer>,
    animation_pipelines: Option<animation::Pipelines>,
    animations_enabled: bool,
    bind_group: wgpu::BindGroup,
    ready_letters: wgpu::BindGroup,
    lettering: wgpu::TextureView,
    bind_group_layout: wgpu::BindGroupLayout,
    globals: wgpu::Buffer,
    uploaded_globals: Cell<Option<Globals>>,
    sampler: wgpu::Sampler,
    instance_buffer: InstanceBuffer,
    staging_belt: StagingBelt,
    batch_buckets: HashMap<(u32, u16, crate::animation::Blend), BatchBucket>,
    batch_vertices: Vec<crate::animation::Vertex>,
    batch_vertex_buffers: [wgpu::Buffer; BATCH_BUFFER_SLOTS],
    batch_vertex_slot: usize,
    batch_vertex_capacity: usize,
    identity_instance: wgpu::Buffer,
    warmup_vertices: wgpu::Buffer,
    warmup_target: Option<wgpu::Texture>,
    render_ops: Vec<RenderOp>,
    coalesced_ops: Vec<RenderOp>,
    staged_instances: Vec<Instance>,
    staged_gpu_instances: Vec<GpuInstance>,
    staged_instance_buffers: [wgpu::Buffer; BATCH_BUFFER_SLOTS],
    staged_instance_slot: usize,
    staged_instance_capacity: usize,
    role_ranks: Vec<(u32, u32)>,
    peak_frame_instances: usize,
    frame_diagnostics: FrameDiagnostics,
    background_cache: BackgroundCache,
    scene_instances: SceneInstanceBuilder,
    skin: Option<Skin>,
    skin_enabled: bool,
    surface_srgb: bool,
    surface_format: String,
    backend: String,
    object_scale: f32,
    caption_layout: Option<(f32, f32)>,
    multi_fx: MultiFx,
    alternate_hits: [bool; 2],
    background_style: u32,
    frame_style: u32,
    lane_guide: bool,
    /// Procedural playfield furniture (lane dividers, outer border, hit-zone tint, entry
    /// lines); the base panel stays because it is the background itself. Both clients keep
    /// this on permanently — the player-facing switch is the judgement-zone overlay below.
    playfield_decor: bool,
    /// Draw the fixed touch-judgement zones as faint corner brackets. Separate from
    /// `playfield_decor`: a player option in both clients ("判定区域显示"), default off.
    judge_area_overlay: bool,
    fit: Fit,
    /// X positions of the judgement-point rings on the auxiliary line. BASIC/MEDIUM use the
    /// two outer slots, HARD/WHITE HARD all three (measured on the original, docs/ui-design.md);
    /// the caller derives the count from the difficulty key, since community charts carry no
    /// reliable per-difficulty ring metadata.
    ring_xs: Vec<f32>,
    /// Judgement-line palette per screen half `(upper_red, lower_red)`.
    /// The initial palette matches single play on the red side.
    half_red: (bool, bool),
    beam_color: Option<[f32; 3]>,
    diagnostics: DiagnosticsHandle,
}

impl Renderer {
    /// Web entry point: the browser has no blocking device request, so the adapter and device are
    /// requested asynchronously before the shared set-up runs. WebGL2 downlevel limits.
    #[cfg(target_arch = "wasm32")]
    pub async fn new_web(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Renderer, RenderInitError> {
        let adapter = request_adapter(instance, &surface).await.map_err(|e| {
            RenderInitError::NoAdapter(format!(
                "no WebGL2 adapter ({e}); enable hardware acceleration or try another browser"
            ))
        })?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("rbrender"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| RenderInitError::Device(format!("device request: {e}")))?;
        Renderer::from_device(device, queue, surface, &adapter, width, height)
    }

    /// Native entry point (Android player, desktop tools): blocking adapter/device request with
    /// GLES3-class downlevel limits, so one pipeline description runs on Vulkan and GLES alike.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Renderer, RenderInitError> {
        let adapter = pollster::block_on(request_adapter(instance, &surface)).map_err(|e| {
            RenderInitError::NoAdapter(format!("no Vulkan/GLES adapter for this surface ({e})"))
        })?;
        // The adapter's own limits: `downlevel_defaults` pins textures to 2048px, which is
        // smaller than flagship phone screens (2712px) and the arcade atlas height (8192px) —
        // surface configure then fails validation and the renderer aborts. GLES3 hardware
        // universally exposes at least 4096-16384, so the device limits stay compatible with
        // the single pipeline description either way.
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("rbrender"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            ..Default::default()
        }))
        .map_err(|e| RenderInitError::Device(format!("device request: {e}")))?;
        Renderer::from_device(device, queue, surface, &adapter, width, height)
    }

    /// Shared set-up once a device exists; synchronous on every platform.
    fn from_device(
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface: wgpu::Surface<'static>,
        adapter: &wgpu::Adapter,
        width: u32,
        height: u32,
    ) -> Result<Renderer, RenderInitError> {
        let width = width.max(1);
        let height = height.max(1);
        let limit = device.limits().max_texture_dimension_2d;
        let width = width.min(limit);
        let height = height.min(limit);
        let info = adapter.get_info();
        let backend = format!("{:?} / {}", info.backend, info.name);
        let diagnostics = DiagnosticsHandle::new(&device);

        let mut config = surface
            .get_default_config(adapter, width, height)
            .ok_or_else(|| RenderInitError::Surface("no usable configuration".into()))?;
        config.desired_maximum_frame_latency = 2;
        // The cabinet blends its 8-bit texture and vertex colors directly. A
        // linear UNORM attachment preserves that arithmetic. Some
        // presenters expose only an sRGB attachment.
        let unorm = config.format.remove_srgb_suffix();
        if surface.get_capabilities(adapter).formats.contains(&unorm) {
            config.format = unorm;
        }
        surface.configure(&device, &config);
        let surface_srgb = config.format.is_srgb();
        let surface_format = format!("{:?}", config.format);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rbviewer quads"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("shader.wgsl"),
                    "\n",
                    include_str!("reflec.wgsl")
                )
                .into(),
            ),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rbviewer globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rbviewer pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("rbviewer quads"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<GpuInstance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &INSTANCE_ATTRS,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("rbviewer globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("rbviewer atlas sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let white = create_white_texture(&device, &queue);
        let white_view = white.create_view(&wgpu::TextureViewDescriptor::default());
        let lettering = lettering_view(
            &device,
            &queue,
            surface_srgb,
            "gameplay lettering",
            include_bytes!("../assets/lettering.png"),
            lettering::SHEET_SIZE,
        );
        let bind_group = create_bind_group(
            &device,
            &bind_group_layout,
            &globals,
            &sampler,
            &white_view,
            &lettering,
        );
        let ready_view = lettering_view(
            &device,
            &queue,
            surface_srgb,
            "READY lettering",
            include_bytes!("../assets/ready.png"),
            [448, 512],
        );
        let ready_letters = create_bind_group(
            &device,
            &bind_group_layout,
            &globals,
            &sampler,
            &ready_view,
            &lettering,
        );
        let instance_buffer = InstanceBuffer::new(&device, INITIAL_INSTANCE_CAPACITY);
        let staging_belt = StagingBelt::new(device.clone(), STAGING_CHUNK_SIZE);
        let batch_vertex_buffers = std::array::from_fn(|_| {
            create_batch_vertex_buffer(&device, INITIAL_BATCH_VERTEX_CAPACITY)
        });
        let staged_instance_buffers = std::array::from_fn(|_| {
            create_instance_staging_buffer(&device, INITIAL_INSTANCE_CAPACITY)
        });
        let identity_instance = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rbviewer batch identity instance"),
            contents: bytemuck::bytes_of(&GpuInstance::IDENTITY),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let warmup_triangle = [
            crate::animation::Vertex {
                position: [-1.0, -1.0],
                uv: [0.0, 0.0],
                mult: [1.0; 4],
                add: [0.0; 4],
                w: 1.0,
            },
            crate::animation::Vertex {
                position: [0.0, -1.0],
                uv: [1.0, 0.0],
                mult: [1.0; 4],
                add: [0.0; 4],
                w: 1.0,
            },
            crate::animation::Vertex {
                position: [-1.0, 0.0],
                uv: [0.0, 1.0],
                mult: [1.0; 4],
                add: [0.0; 4],
                w: 1.0,
            },
        ];
        let warmup_vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("rbviewer warmup vertices"),
            contents: bytemuck::cast_slice(&warmup_triangle),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Ok(Renderer {
            surface,
            adapter: adapter.clone(),
            device,
            queue,
            config,
            pipeline,
            animations: Default::default(),
            hud_swing: crate::animation::HudSwing::builtin(),
            hard_hud_swing: crate::animation::HudSwing::builtin_hard(),
            hard_bar_swing: crate::animation::HudSwing::builtin_hard_bar(),
            bigbang_shake: true,
            danger: DangerState::default(),
            preview: None,
            animation_pipelines: None,
            animations_enabled: true,
            ready_letters,
            lettering,
            bind_group,
            bind_group_layout,
            globals,
            uploaded_globals: Cell::new(None),
            sampler,
            instance_buffer,
            staging_belt,
            batch_buckets: HashMap::new(),
            batch_vertices: Vec::with_capacity(INITIAL_BATCH_VERTEX_CAPACITY),
            batch_vertex_buffers,
            batch_vertex_slot: 0,
            batch_vertex_capacity: INITIAL_BATCH_VERTEX_CAPACITY,
            identity_instance,
            warmup_vertices,
            warmup_target: None,
            render_ops: Vec::with_capacity(64),
            coalesced_ops: Vec::with_capacity(64),
            staged_instances: Vec::with_capacity(INITIAL_INSTANCE_CAPACITY),
            staged_gpu_instances: Vec::with_capacity(INITIAL_INSTANCE_CAPACITY),
            staged_instance_buffers,
            staged_instance_slot: 0,
            staged_instance_capacity: INITIAL_INSTANCE_CAPACITY,
            role_ranks: Vec::with_capacity(32),
            peak_frame_instances: 0,
            frame_diagnostics: FrameDiagnostics::default(),
            background_cache: BackgroundCache::new(),
            scene_instances: SceneInstanceBuilder::new(),
            skin: None,
            skin_enabled: false,
            surface_srgb,
            surface_format,
            backend,
            object_scale: 1.0,
            caption_layout: None,
            multi_fx: MultiFx::Standard,
            alternate_hits: [false; 2],
            background_style: 0,
            frame_style: 0,
            lane_guide: true,
            playfield_decor: true,
            judge_area_overlay: false,
            fit: Fit::default(),
            ring_xs: vec![128.0, 384.0, 640.0],
            half_red: (false, true),
            beam_color: Some([1.0, 0.78, 0.20]),
            diagnostics,
        })
    }

    /// Object size factor from the customize slider. The arcade slider runs -3 (MINI) to +1
    /// (MAX); the exact curve is not documented, the viewer uses a linear 10% per step.
    pub fn set_object_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.1 {
            self.object_scale = scale;
        }
    }

    pub fn set_hit_styles(&mut self, alternate_lower: bool, alternate_upper: bool) {
        self.alternate_hits = [alternate_lower, alternate_upper];
    }

    /// Stage background movie index (`gmbg_00..02`); `u32::MAX` means none (plain panel).
    pub fn set_background_style(&mut self, style: u32) {
        self.background_style = style;
    }

    /// Stage frame movie index (`gmframe_00..05`); `u32::MAX` means no frame overlay.
    pub fn set_frame_style(&mut self, style: u32) {
        self.frame_style = style;
    }

    pub fn set_multi_fx_classic(&mut self, classic: bool) {
        self.multi_fx = if classic {
            MultiFx::Classic
        } else {
            MultiFx::Standard
        };
    }

    /// How the logical field fits the surface. The web viewer keeps the default letterbox;
    /// the Android player switches to width-first so the field always spans the phone width
    /// and only the dead vertical margin crops on wider screens.
    pub fn set_fit(&mut self, fit: Fit) {
        self.fit = fit;
    }

    pub fn fit(&self) -> Fit {
        self.fit
    }

    /// Judgement-point ring x positions; see the `ring_xs` field docs.
    pub fn set_ring_xs(&mut self, xs: Vec<f32>) {
        if !xs.is_empty() {
            self.ring_xs = xs;
        }
    }

    pub fn ring_xs(&self) -> &[f32] {
        &self.ring_xs
    }

    /// The lower half is local in single play and chart side 1 in dual play.
    pub fn set_player_side(&mut self, player_side: u8) {
        let lower_side = if player_side == 2 { 1 } else { player_side };
        let lower_red = rbviewer_core::scene::is_red_chart_side(lower_side);
        self.set_half_red(!lower_red, lower_red);
    }

    /// Select the chart palette shown on each screen half.
    pub fn set_half_red(&mut self, upper_red: bool, lower_red: bool) {
        self.half_red = (upper_red, lower_red);
    }

    /// Simultaneous-beam color; `None` hides the beam. See `VisualStyle::beam_color`.
    pub fn set_beam_color(&mut self, color: Option<[f32; 3]>) {
        self.beam_color = color;
    }

    pub fn set_lane_guide(&mut self, enabled: bool) {
        self.lane_guide = enabled;
    }

    pub fn set_playfield_decor(&mut self, enabled: bool) {
        self.playfield_decor = enabled;
    }

    /// Show the fixed touch-judgement zones (product extension).
    pub fn set_judge_area_overlay(&mut self, enabled: bool) {
        self.judge_area_overlay = enabled;
    }

    /// Switch of the bigbang HUD shake, the arcade's customize page 4 option.
    pub fn set_bigbang_shake(&mut self, enabled: bool) {
        self.bigbang_shake = enabled;
    }

    /// Player caption scale and fraction from the line towards the ring. The
    /// viewer uses the cabinet placements until a client requests its own layout.
    pub fn set_caption_layout(&mut self, scale: f32, fraction: f32) {
        self.caption_layout = Some((scale.clamp(0.5, 2.0), fraction.clamp(0.2, 0.8)));
    }

    /// Imported or built-in lettering covers each ordinary judgement slot.
    pub fn draws_caption(&self, grade: rbviewer_core::scene::Grade) -> bool {
        use rbviewer_core::scene::Grade;
        matches!(
            grade,
            Grade::Just | Grade::Great | Grade::Good | Grade::Keep | Grade::Miss
        )
    }

    /// Android supplies text when the active atlas lacks the five labels or digit set.
    pub fn draws_judge_counts(&self) -> bool {
        self.skin_enabled && self.skin.as_ref().is_some_and(|skin| skin.has_counter_row)
    }

    /// Local score and combo rows supplied by the active atlas.
    pub fn score_rows(&self, unbroken: bool) -> (bool, bool) {
        self.skin
            .as_ref()
            .filter(|_| self.skin_enabled)
            .map_or((false, false), |skin| {
                skin.score_panel.local_rows(self.half_red.1, unbroken)
            })
    }

    pub fn backend(&self) -> &str {
        &self.backend
    }

    /// Negotiated surface format (`Bgra8UnormSrgb` etc.): sRGB conversion in the shader depends
    /// on it, so a mismatch shows up as washed-out or crushed colours.
    pub fn surface_format(&self) -> &str {
        &self.surface_format
    }

    /// Size of the letterboxed surface in physical pixels.
    pub fn surface_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Install a skin atlas. The pixel buffer is RGBA8 with rows top-to-bottom; the manifest
    /// comes from the imported skin pack.
    pub fn set_skin(
        &mut self,
        manifest_json: &str,
        pixels: &[u8],
        width: u32,
        height: u32,
    ) -> Result<String, String> {
        let manifest: SkinManifest =
            serde_json::from_str(manifest_json).map_err(|e| format!("skin manifest: {e}"))?;
        if manifest.atlas.width != width || manifest.atlas.height != height {
            return Err(format!(
                "skin atlas mismatch: manifest {}x{}, image {}x{}",
                manifest.atlas.width, manifest.atlas.height, width, height
            ));
        }
        if width == 0 || height == 0 {
            return Err("skin atlas has zero extent".into());
        }
        let limit = self.device.limits().max_texture_dimension_2d;
        if width > limit || height > limit {
            return Err(format!(
                "skin atlas {width}x{height} exceeds device texture limit {limit}"
            ));
        }
        let expected = usize::try_from(u64::from(width) * u64::from(height) * 4)
            .map_err(|_| "skin atlas extent overflow".to_owned())?;
        if pixels.len() < expected {
            return Err(format!(
                "skin pixels too short: {} < {}",
                pixels.len(),
                expected
            ));
        }
        for (name, sprite) in &manifest.sprites {
            let right = sprite.x.checked_add(sprite.w);
            let bottom = sprite.y.checked_add(sprite.h);
            if sprite.w == 0
                || sprite.h == 0
                || right.is_none_or(|right| right > width)
                || bottom.is_none_or(|bottom| bottom > height)
            {
                return Err(format!(
                    "skin sprite {name:?} lies outside the {width}x{height} atlas"
                ));
            }
        }

        let format = if self.surface_srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rbviewer skin atlas"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels[..expected],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            extent,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = create_bind_group(
            &self.device,
            &self.bind_group_layout,
            &self.globals,
            &self.sampler,
            &view,
            &self.lettering,
        );

        let sprite_count = manifest.sprites.len();
        let role_count = manifest.roles.len();
        self.background_cache.invalidate();
        let roles = skin::resolve_roles(manifest.roles, &manifest.sprites);
        let mut skin = Skin {
            score_panel: Default::default(),
            has_counter_row: false,
            sprites: manifest.sprites,
            roles,
            atlas_w: width,
            atlas_h: height,
            hot: Default::default(),
        };
        skin.score_panel = score::ScorePanel::load(&skin);
        skin.has_counter_row = gauges::has_counter_row(&skin);
        skin.warm_hot();
        self.skin = Some(skin);
        self.skin_enabled = true;
        self.prewarm();
        Ok(serde_json::json!({
            "sprites": sprite_count,
            "roles": role_count,
            "atlas": { "width": width, "height": height },
        })
        .to_string())
    }

    pub fn set_skin_enabled(&mut self, enabled: bool) {
        if self.skin.is_some() && self.skin_enabled != enabled {
            self.skin_enabled = enabled;
            self.background_cache.invalidate_upload();
        }
    }

    pub fn set_animations(
        &mut self,
        assets: &crate::animation::AnimationAssets,
    ) -> Result<(), String> {
        self.set_animation_layers(assets, |_| true)
    }

    /// Menu surfaces upload only their own artwork; the field owns its separate GPU cache.
    pub fn set_animation_layers(
        &mut self,
        assets: &crate::animation::AnimationAssets,
        include: impl Fn(crate::animation::Role) -> bool,
    ) -> Result<(), String> {
        let layers = animation::upload_layers(self, assets, include)?;
        if let Some(swing) = &assets.hud_swing {
            self.hud_swing = swing.clone();
        }
        if let Some(swing) = &assets.hard_hud_swing {
            self.hard_hud_swing = swing.clone();
        }
        if let Some(swing) = &assets.hard_bar_swing {
            self.hard_bar_swing = swing.clone();
        }
        if !layers.is_empty() && self.animation_pipelines.is_none() {
            self.animation_pipelines = Some(animation::pipelines(self));
        }
        self.animations = layers;
        self.prewarm();
        Ok(())
    }

    /// Drop every installed animation layer before a batched rebuild.
    pub fn clear_animation_layers(&mut self) {
        self.animations.clear();
    }

    /// Upload one archive's roles and merge them into the installed layers. Callers decode
    /// one archive at a time so only its decoded pixels are resident during the upload, then
    /// call [`Self::finish_animation_layers`] once the whole set is installed.
    pub fn append_animation_layers(
        &mut self,
        assets: &crate::animation::AnimationAssets,
        include: impl Fn(crate::animation::Role) -> bool,
    ) -> Result<(), String> {
        let layers = animation::upload_layers(self, assets, include)?;
        if let Some(swing) = &assets.hud_swing {
            self.hud_swing = swing.clone();
        }
        if let Some(swing) = &assets.hard_hud_swing {
            self.hard_hud_swing = swing.clone();
        }
        if let Some(swing) = &assets.hard_bar_swing {
            self.hard_bar_swing = swing.clone();
        }
        if !layers.is_empty() && self.animation_pipelines.is_none() {
            self.animation_pipelines = Some(animation::pipelines(self));
        }
        self.animations.extend(layers);
        Ok(())
    }

    /// Warm the animation paths after a batched rebuild. Doing this once at the end avoids
    /// re-prewarming every installed layer after each archive.
    pub fn finish_animation_layers(&mut self) {
        self.prewarm();
    }

    /// Execute one tiny offscreen pass covering every blend pipeline and texture binding.
    ///
    /// ANGLE compiles/initializes shader and texture state lazily on first use. Left until the
    /// first dense playfield frame, those one-time 20-75 ms stalls show up as dropped frames.
    /// Warming during skin/animation installation moves that work into loading instead.
    fn prewarm(&mut self) {
        if self.warmup_target.is_none() {
            self.warmup_target = Some(self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("rbviewer warmup target"),
                size: wgpu::Extent3d {
                    width: 8,
                    height: 8,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            }));
        }
        let view = self
            .warmup_target
            .as_ref()
            .expect("warmup target was just created")
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rbviewer warmup"),
            });
        {
            let attachment = Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color(self.surface_srgb)),
                    store: wgpu::StoreOp::Store,
                },
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rbviewer warmup"),
                color_attachments: &[attachment],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.identity_instance.slice(..));
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
            pass.set_bind_group(0, &self.ready_letters, &[]);
            pass.draw(0..3, 0..1);

            if let Some(pipelines) = &self.animation_pipelines {
                pass.set_vertex_buffer(0, self.warmup_vertices.slice(..));
                pass.set_vertex_buffer(1, self.identity_instance.slice(..));
                pass.set_bind_group(0, &self.bind_group, &[]);
                for pipeline in pipelines {
                    pass.set_pipeline(pipeline);
                    pass.draw(0..3, 0..1);
                }
                pass.set_pipeline(&pipelines[0]);
                for layer in self.animations.values() {
                    layer.for_each_bind_group(|group| {
                        pass.set_bind_group(0, group, &[]);
                        pass.draw(0..3, 0..1);
                    });
                }
            }
        }
        self.queue.submit(Some(encoder.finish()));
    }

    pub fn set_animations_enabled(&mut self, enabled: bool) {
        self.animations_enabled = enabled;
    }

    pub fn ready_frames(&self) -> i32 {
        self.animations
            .get(&(crate::animation::Role::Ready as u32))
            .filter(|_| self.animations_enabled)
            .map_or(rbviewer_core::playback::BUILTIN_READY_FRAMES, |layer| {
                layer.duration() as i32
            })
    }

    /// Swapchain depth (frames the presenter may queue). The default is 2; a latency-sensitive
    /// player may lower it to 1 where the platform allows. Reconfigures the surface.
    pub fn set_maximum_frame_latency(&mut self, frames: u32) {
        let frames = frames.clamp(1, 3);
        if self.config.desired_maximum_frame_latency != frames {
            self.config.desired_maximum_frame_latency = frames;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        let limit = self.device.limits().max_texture_dimension_2d;
        let width = width.min(limit);
        let height = height.min(limit);
        if width == self.config.width && height == self.config.height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn has_animation(&self, role: crate::animation::Role) -> bool {
        self.animations_enabled && self.animations.contains_key(&(role as u32))
    }

    pub fn animation_frames(&self, role: crate::animation::Role) -> usize {
        self.animations
            .get(&(role as u32))
            .filter(|_| self.animations_enabled)
            .map_or(0, animation::AnimationLayer::duration)
    }

    /// Fold this frame's animation instances into role/subdraw buckets. Every instance of a
    /// bucket shares the authored subdraw, so one non-instanced draw covers all of them. The
    /// authored subdraw order stays intact; only different instances of the same role are
    /// coalesced.
    fn prepare_animation_batches(
        &mut self,
        enabled: bool,
        ready: &std::ops::Range<u32>,
    ) -> BatchStats {
        self.render_ops.clear();
        self.batch_vertices.clear();
        self.staged_instances.clear();
        for bucket in self.batch_buckets.values_mut() {
            bucket.first = u32::MAX;
            bucket.vertices.clear();
        }
        let mut stats = BatchStats::default();
        let instances_len = self.instance_buffer.len();
        if instances_len == 0 {
            return stats;
        }
        if !enabled || self.animations.is_empty() {
            push_quad_splits(
                &mut self.render_ops,
                QuadSource::Instances,
                0,
                instances_len as u32,
                ready,
            );
            return stats;
        }
        let animations = &self.animations;
        let instances = self.instance_buffer.instances();
        self.role_ranks.clear();
        let mut ordinary_start = 0usize;
        let mut i = 0usize;
        while i < instances.len() {
            let role = instances[i].animation_id;
            if role == 0 {
                i += 1;
                continue;
            }
            let Some(layer) = animations.get(&role) else {
                i += 1;
                continue;
            };
            let sampled = layer.sample_key(instances[i].animation_tick);
            if ordinary_start < i {
                self.render_ops.push(RenderOp::Quads {
                    order: ordinary_start as u32,
                    source: QuadSource::Instances,
                    ready: false,
                    start: ordinary_start as u32,
                    end: i as u32,
                });
            }
            let rank = match self.role_ranks.iter().find(|(id, _)| *id == role) {
                Some(&(_, rank)) => rank,
                None => {
                    let rank = self.role_ranks.len() as u32;
                    self.role_ranks.push((role, rank));
                    rank
                }
            };
            let end = animation_run_end(instances, i, sampled, |tick| layer.sample_key(tick));
            stats.runs += 1;
            stats.instances += end - i;
            stats.single_runs += usize::from(end - i == 1);
            let batch = layer.atlas.as_ref().and_then(|atlas| {
                let range = atlas.frame_ranges.get(&sampled)?;
                Some((atlas, atlas.draws.get(range.clone())?))
            });
            if let Some((atlas, draws)) = batch {
                for (group, draw) in draws.iter().enumerate() {
                    let Some(source) = atlas
                        .source_vertices
                        .get(draw.vertices.start as usize..draw.vertices.end as usize)
                    else {
                        continue;
                    };
                    let key = (role, group as u16, draw.blend);
                    let bucket = self
                        .batch_buckets
                        .entry(key)
                        .or_insert_with(|| BatchBucket {
                            first: u32::MAX,
                            vertices: Vec::new(),
                        });
                    bucket.first = bucket.first.min(i as u32);
                    for instance in &instances[i..end] {
                        push_transformed_vertices(&mut bucket.vertices, source, instance);
                    }
                }
            } else {
                self.render_ops.push(RenderOp::Fallback {
                    order: i as u32,
                    rank,
                    role,
                    sampled,
                    start: i as u32,
                    end: end as u32,
                });
            }
            i = end;
            ordinary_start = i;
        }
        if ordinary_start < instances.len() {
            self.render_ops.push(RenderOp::Quads {
                order: ordinary_start as u32,
                source: QuadSource::Instances,
                ready: false,
                start: ordinary_start as u32,
                end: instances.len() as u32,
            });
        }
        for (&(role, group, blend), bucket) in &self.batch_buckets {
            if bucket.vertices.is_empty() {
                continue;
            }
            self.render_ops.push(RenderOp::Batch {
                order: bucket.first,
                rank: self
                    .role_ranks
                    .iter()
                    .find(|(id, _)| *id == role)
                    .map_or(0, |&(_, rank)| rank),
                role,
                group,
                blend,
                vertices: 0..0,
            });
        }
        self.render_ops.sort_by_key(RenderOp::key);
        self.coalesce_quad_ops(ready);
        self.upload_staged_instances();
        let mut offset = 0u32;
        for op in &mut self.render_ops {
            if let RenderOp::Batch {
                role,
                group,
                blend,
                vertices,
                ..
            } = op
            {
                let bucket = &self.batch_buckets[&(*role, *group, *blend)];
                let len = bucket.vertices.len() as u32;
                stats.draws += 1;
                stats.vertices += len as usize;
                self.batch_vertices.extend_from_slice(&bucket.vertices);
                *vertices = offset..offset + len;
                offset += len;
            }
        }
        self.upload_batch_vertices();
        stats
    }

    /// Fold every ordinary range that is adjacent in the final draw order into one staged
    /// range. Animation batches sort at the first instance of their role/group/blend, so later
    /// animation instances leave gaps in the instance buffer even when no draw op separates the
    /// ordinary ranges. Copying those ranges back-to-back preserves their exact draw order.
    fn coalesce_quad_ops(&mut self, ready: &std::ops::Range<u32>) {
        let mut remaining = std::mem::take(&mut self.render_ops);
        let mut out = std::mem::take(&mut self.coalesced_ops);
        out.clear();
        coalesce_quads(
            &mut remaining,
            self.instance_buffer.instances(),
            ready,
            &mut self.staged_instances,
            &mut out,
        );
        self.render_ops = out;
        self.coalesced_ops = remaining;
    }

    fn upload_staged_instances(&mut self) {
        if self.staged_instances.len() > self.staged_instance_capacity {
            self.staged_instance_capacity = self.staged_instances.len().next_power_of_two();
            self.staged_instance_buffers = std::array::from_fn(|_| {
                create_instance_staging_buffer(&self.device, self.staged_instance_capacity)
            });
            self.staged_instance_slot = 0;
        }
        self.staged_instance_slot = (self.staged_instance_slot + 1) % BATCH_BUFFER_SLOTS;
        if !self.staged_instances.is_empty() {
            pack_instances(&self.staged_instances, &mut self.staged_gpu_instances);
            self.queue.write_buffer(
                &self.staged_instance_buffers[self.staged_instance_slot],
                0,
                bytemuck::cast_slice(&self.staged_gpu_instances),
            );
        }
    }

    fn upload_batch_vertices(&mut self) {
        if self.batch_vertices.len() > self.batch_vertex_capacity {
            self.batch_vertex_capacity = self.batch_vertices.len().next_power_of_two();
            self.batch_vertex_buffers = std::array::from_fn(|_| {
                create_batch_vertex_buffer(&self.device, self.batch_vertex_capacity)
            });
            self.batch_vertex_slot = 0;
        }
        self.batch_vertex_slot = (self.batch_vertex_slot + 1) % BATCH_BUFFER_SLOTS;
        if !self.batch_vertices.is_empty() {
            self.queue.write_buffer(
                &self.batch_vertex_buffers[self.batch_vertex_slot],
                0,
                bytemuck::cast_slice(&self.batch_vertices),
            );
        }
    }

    /// Draw one scene. `show_opponent` controls the upper-half guide lines; the scene itself has
    /// already been filtered by the playback layer.
    pub fn render(&mut self, scene: Option<&Scene>, show_opponent: bool) -> bool {
        self.frame_diagnostics = FrameDiagnostics::default();
        let mut frame_diagnostics = FrameDiagnostics::default();
        let (scale, offset) = view_transform_fit(self.config.width, self.config.height, self.fit);
        self.instance_buffer.advance_slot();
        self.instance_buffer.clear();
        let mut ready_range = 0..0;
        {
            let instances = self.instance_buffer.data_mut();
            let skin = self.skin.as_ref().filter(|_| self.skin_enabled);
            let geo = scene.map(|scene| scene.geo).unwrap_or_default();
            let background = scene
                .filter(|_| self.animations_enabled)
                .and_then(|s| BackgroundMovie::select(s, self.background_style, &self.animations));
            self.background_cache.prepare(
                show_opponent,
                geo,
                self.surface_srgb,
                skin.is_some(),
                self.playfield_decor,
                background,
            );
            instances.extend_from_slice(self.background_cache.instances());
            let line_alpha = scene.map_or([1.0; 2], |s| {
                [s.judge_line_center_percent, s.judge_line_glow_percent]
                    .map(|p| f32::from(p) / 100.0)
            });
            background::draw_judge_line(
                instances,
                skin,
                geo.line_local as f32,
                self.half_red.1,
                line_alpha,
                self.surface_srgb,
            );
            if show_opponent {
                background::draw_judge_line(
                    instances,
                    skin,
                    geo.line_opponent as f32,
                    self.half_red.0,
                    line_alpha,
                    self.surface_srgb,
                );
            }
            let clips = note_animation::NoteClips(
                self.animations_enabled
                    .then_some(&self.animations)
                    .filter(|layers| scene.is_some() && !layers.is_empty()),
            );
            // : the six glows advance with the stage background even during READY.
            let tick = scene.map_or(0, |s| s.stage_tick);
            // The HUD shake counts from the latest local bigbang hit, never from the stage
            // clock: a disabled switch reads as no shake at all.
            let shake = shake_tick(self.bigbang_shake, scene.and_then(|s| s.bigbang_hit_age));
            let hard = scene.is_some_and(|s| s.gauge_mode.is_hard());
            let hud_x = if hard {
                self.hard_hud_swing.at(shake)
            } else {
                self.hud_swing.at(shake)
            };
            let bar_x = self.hard_bar_swing.at(shake);
            if let Some(scene) = scene {
                if hard {
                    clips.hard_hud(
                        instances,
                        scene,
                        skin,
                        self.half_red,
                        show_opponent && scene.score_readouts[1].is_some(),
                        hud_x,
                        bar_x,
                        self.surface_srgb,
                    );
                } else {
                    if let Some(sk) = skin {
                        sk.score_panel.draw(
                            instances,
                            scene,
                            sk,
                            self.half_red,
                            hud_x,
                            self.surface_srgb,
                        );
                    }
                    clips.gauges(
                        instances,
                        scene,
                        skin,
                        self.half_red,
                        show_opponent && scene.score_readouts[1].is_some(),
                        hud_x,
                        self.surface_srgb,
                    );
                }
                let wanted = hard && scene.life[0].danger();
                let (alpha, effect_alpha) = self.danger.advance(tick, wanted);
                if alpha > 0.0 {
                    let drawn = clips.sprite(
                        instances,
                        crate::animation::Role::Danger,
                        (PLAY_W / 2.0, PLAY_H / 2.0),
                        tick,
                        1.0,
                        0.0,
                        alpha,
                    );
                    if !drawn {
                        clips.danger_bands(instances, skin, tick, alpha, self.surface_srgb);
                    }
                }
                if effect_alpha > 0.0
                    && !clips.sprite(
                        instances,
                        crate::animation::Role::DangerEff,
                        (PLAY_W / 2.0, PLAY_H / 2.0),
                        tick,
                        1.0,
                        0.0,
                        effect_alpha,
                    )
                {
                    clips.danger_wash(instances, effect_alpha, self.surface_srgb);
                }
            }
            let pulse = scene.map_or(1.0, |s| s.beat_pulse);
            for (upper, y, red) in [
                (false, geo.aux_local, self.half_red.1),
                (true, geo.aux_opponent, self.half_red.0),
            ] {
                if upper && !show_opponent {
                    continue;
                }
                rings::RingRow {
                    upper,
                    y: y as f32,
                    red,
                    scale: self.object_scale,
                    entry_alpha: line_alpha[0],
                }
                .draw(
                    instances,
                    &self.ring_xs,
                    skin,
                    clips,
                    tick,
                    pulse,
                    self.surface_srgb,
                );
            }
            if let Some(scene) = scene {
                ready_range = self.scene_instances.push_scene_instances(
                    instances,
                    scene,
                    self.surface_srgb,
                    skin,
                    clips,
                    VisualStyle {
                        frame_style: self.frame_style,
                        object_scale: self.object_scale,
                        caption_layout: self.caption_layout,
                        multi_fx: self.multi_fx,
                        alternate_hits: self.alternate_hits,
                        lane_guide: self.lane_guide,
                        judge_area_overlay: self.judge_area_overlay,
                        beam_color: self.beam_color,
                    },
                );
                // The failed shutter covers the field, notes and captions (CStageFailedShutter).
                if let Some(age) = scene.failed_age {
                    clips.failed_shutter(instances, age, self.surface_srgb);
                }
            }
        }

        self.peak_frame_instances = self.peak_frame_instances.max(self.instance_buffer.len());
        if self.instance_buffer.ensure_capacity(&self.device) {
            self.background_cache.invalidate_upload();
        }
        self.background_cache.upload_if_changed(
            &self.queue,
            self.instance_buffer.buffer(),
            self.instance_buffer.slot(),
        );

        let globals = Globals { scale, offset };
        if self.uploaded_globals.get() != Some(globals) {
            self.queue
                .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
            self.uploaded_globals.set(Some(globals));
        }
        let batch_stats = self.prepare_animation_batches(
            scene.is_some() && self.animations_enabled && self.animation_pipelines.is_some(),
            &ready_range,
        );
        frame_diagnostics.animation_runs = batch_stats.runs;
        frame_diagnostics.animation_single_runs = batch_stats.single_runs;
        frame_diagnostics.animation_instances = batch_stats.instances;
        frame_diagnostics.animation_batch_draws = batch_stats.draws;
        frame_diagnostics.animation_batch_vertices = batch_stats.vertices;

        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => texture,
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.record_surface_error("surface needs reconfiguration");
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                self.record_surface_error("surface acquisition timed out");
                return false;
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                self.record_surface_error("surface is occluded");
                return false;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                self.record_surface_error("surface validation failed");
                return false;
            }
        };
        let view = texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("rbviewer frame"),
            });
        let background_len = self.background_cache.len();
        self.instance_buffer
            .upload_dynamic(&mut self.staging_belt, &mut encoder, background_len);
        {
            let attachment = Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color(self.surface_srgb)),
                    store: wgpu::StoreOp::Store,
                },
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("rbviewer frame"),
                color_attachments: &[attachment],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            let (sx, sy, sw, sh) =
                playfield_rect_fit(self.config.width, self.config.height, self.fit);
            pass.set_scissor_rect(sx, sy, sw, sh);
            let mut quads_active = false;
            let mut quad_source = None;
            let mut batch_buffers = false;
            let mut batch_blend = None;
            let mut batch_role = None;
            for op in &self.render_ops {
                match op {
                    RenderOp::Quads {
                        source,
                        ready,
                        start,
                        end,
                        ..
                    } => {
                        frame_diagnostics.ordinary_quad_draw_calls += self.draw_quads(
                            &mut pass,
                            *source,
                            *start..*end,
                            *ready,
                            &mut quads_active,
                            &mut quad_source,
                        );
                        batch_buffers = false;
                        batch_blend = None;
                        batch_role = None;
                    }
                    RenderOp::Batch {
                        role,
                        blend,
                        vertices,
                        ..
                    } => {
                        let Some(layer) = self.animations.get(role) else {
                            continue;
                        };
                        let Some(atlas) = &layer.atlas else {
                            continue;
                        };
                        let Some(pipelines) = &self.animation_pipelines else {
                            continue;
                        };
                        let damage_scissor = if *role == crate::animation::Role::Damage as u32 {
                            let Some(scene) = scene else {
                                continue;
                            };
                            // The cabinet frame covers the portion of a border flash outside
                            // gameplay. Clip in screen space, for either anchor.
                            let (x, y, w, h) = field_effect_rect_between_fit(
                                self.config.width,
                                self.config.height,
                                self.fit,
                                scene.geo.border_opponent as f32,
                                scene.geo.border_local as f32,
                            );
                            if h == 0 {
                                continue;
                            }
                            pass.set_scissor_rect(x, y, w, h);
                            true
                        } else {
                            false
                        };
                        if batch_blend != Some(*blend) {
                            pass.set_pipeline(&pipelines[*blend as usize]);
                            batch_blend = Some(*blend);
                        }
                        if batch_role != Some(*role) {
                            pass.set_bind_group(0, atlas.bind_group.as_ref(), &[]);
                            batch_role = Some(*role);
                        }
                        if !batch_buffers {
                            pass.set_vertex_buffer(
                                0,
                                self.batch_vertex_buffers[self.batch_vertex_slot].slice(..),
                            );
                            pass.set_vertex_buffer(1, self.identity_instance.slice(..));
                            batch_buffers = true;
                        }
                        quads_active = false;
                        quad_source = None;
                        pass.draw(vertices.clone(), 0..1);
                        if damage_scissor {
                            pass.set_scissor_rect(sx, sy, sw, sh);
                        }
                    }
                    RenderOp::Fallback {
                        role,
                        sampled,
                        start,
                        end,
                        ..
                    } => {
                        let Some(layer) = self.animations.get(role) else {
                            continue;
                        };
                        let Some(pipelines) = &self.animation_pipelines else {
                            continue;
                        };
                        let Some(scene) = scene else {
                            continue;
                        };
                        quads_active = false;
                        quad_source = None;
                        batch_buffers = false;
                        batch_blend = None;
                        batch_role = None;
                        let offset = (*start as usize * size_of::<GpuInstance>()) as u64;
                        pass.set_vertex_buffer(1, self.instance_buffer.buffer().slice(offset..));
                        let count = *end - *start;
                        let damage_scissor = *role == crate::animation::Role::Damage as u32;
                        if damage_scissor {
                            let (x, y, w, h) = field_effect_rect_between_fit(
                                self.config.width,
                                self.config.height,
                                self.fit,
                                scene.geo.border_opponent as f32,
                                scene.geo.border_local as f32,
                            );
                            if h == 0 {
                                continue;
                            }
                            pass.set_scissor_rect(x, y, w, h);
                        }
                        layer.draw_sampled_instances(
                            &mut pass,
                            pipelines,
                            *sampled,
                            self.half_red,
                            scene.difficulty,
                            0..count,
                        );
                        if damage_scissor {
                            pass.set_scissor_rect(sx, sy, sw, sh);
                        }
                    }
                }
            }
        }
        self.frame_diagnostics = frame_diagnostics;
        self.staging_belt.finish();
        self.queue.submit(Some(encoder.finish()));
        self.staging_belt.recall();
        self.queue.present(texture);
        true
    }

    fn draw_quads(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        source: QuadSource,
        range: std::ops::Range<u32>,
        ready: bool,
        active: &mut bool,
        active_source: &mut Option<QuadSource>,
    ) -> usize {
        if range.is_empty() {
            return 0;
        }
        if !*active {
            pass.set_pipeline(&self.pipeline);
            *active = true;
            *active_source = None;
        }
        if *active_source != Some(source) {
            let buffer = match source {
                QuadSource::Instances => self.instance_buffer.buffer().slice(..),
                QuadSource::Staged => {
                    self.staged_instance_buffers[self.staged_instance_slot].slice(..)
                }
            };
            pass.set_vertex_buffer(0, buffer);
            *active_source = Some(source);
        }
        pass.set_bind_group(
            0,
            if ready {
                &self.ready_letters
            } else {
                &self.bind_group
            },
            &[],
        );
        pass.draw(0..6, range);
        1
    }

    fn record_surface_error(&self, message: &str) {
        self.diagnostics.record_surface_error(message);
    }

    pub fn diagnostics_json(&self) -> String {
        self.diagnostics.json(
            self.instance_buffer.len(),
            self.peak_frame_instances,
            self.instance_buffer.capacity(),
            self.frame_diagnostics,
        )
    }
}

/// Extend a contiguous animation run while its role and sampled authored frame match.
fn animation_run_end(
    instances: &[Instance],
    start: usize,
    sampled: (usize, usize),
    sample_key: impl Fn(i32) -> (usize, usize),
) -> usize {
    let id = instances[start].animation_id;
    let mut end = start + 1;
    while end < instances.len()
        && instances[end].animation_id == id
        && sample_key(instances[end].animation_tick) == sampled
    {
        end += 1;
    }
    end
}

fn push_transformed_vertices(
    out: &mut Vec<crate::animation::Vertex>,
    source: &[crate::animation::Vertex],
    instance: &Instance,
) {
    let alpha = instance.color[3];
    let (sin, cos) = (instance.rotation_sin, instance.rotation_cos);
    for vertex in source {
        let x = vertex.position[0] * instance.half[0];
        let y = vertex.position[1] * instance.half[1];
        let rotated_x = cos * x + sin * y;
        let rotated_y = -sin * x + cos * y;
        let mut mult = vertex.mult;
        let mut add = vertex.add;
        mult[3] *= alpha;
        add[3] *= alpha;
        out.push(crate::animation::Vertex {
            position: [
                instance.center[0] + rotated_x,
                instance.center[1] + rotated_y,
            ],
            uv: vertex.uv,
            mult,
            add,
            w: vertex.w,
        });
    }
}

/// Split one ordinary range at the READY text texture boundary. `stage_quad_splits` uses this
/// to keep the lettering bind group in exactly the same spans as `draw_quads` did.
fn quad_spans(
    start: u32,
    end: u32,
    ready: &std::ops::Range<u32>,
) -> ([(u32, u32, bool); 3], usize) {
    let mut spans = [(0, 0, false); 3];
    if start >= end {
        return (spans, 0);
    }
    if ready.is_empty() {
        spans[0] = (start, end, false);
        return (spans, 1);
    }

    let mut count = 0;
    let before_end = end.min(ready.start);
    if start < before_end {
        spans[count] = (start, before_end, false);
        count += 1;
    }
    let ready_start = start.max(ready.start);
    let ready_end = end.min(ready.end);
    if ready_start < ready_end {
        spans[count] = (ready_start, ready_end, true);
        count += 1;
    }
    let after_start = start.max(ready.end);
    if after_start < end {
        spans[count] = (after_start, end, false);
        count += 1;
    }
    (spans, count)
}

fn push_quad_splits(
    out: &mut Vec<RenderOp>,
    source: QuadSource,
    start: u32,
    end: u32,
    ready: &std::ops::Range<u32>,
) {
    let (spans, count) = quad_spans(start, end, ready);
    for &(span_start, span_end, ready_letters) in &spans[..count] {
        out.push(RenderOp::Quads {
            order: span_start,
            source,
            ready: ready_letters,
            start: span_start,
            end: span_end,
        });
    }
}

fn coalesce_quads(
    ops: &mut Vec<RenderOp>,
    instances: &[Instance],
    ready: &std::ops::Range<u32>,
    staged: &mut Vec<Instance>,
    out: &mut Vec<RenderOp>,
) {
    let mut iter = ops.drain(..).peekable();
    let mut in_staged_run = false;
    while let Some(op) = iter.next() {
        match op {
            RenderOp::Quads { start, end, .. } => {
                let followed_by_quad = matches!(iter.peek(), Some(RenderOp::Quads { .. }));
                if followed_by_quad || in_staged_run {
                    stage_quad_splits(out, staged, instances, start, end, ready);
                    in_staged_run = true;
                } else {
                    push_quad_splits(out, QuadSource::Instances, start, end, ready);
                }
            }
            other => {
                out.push(other);
                in_staged_run = false;
            }
        }
    }
}

fn stage_quad_splits(
    out: &mut Vec<RenderOp>,
    staged: &mut Vec<Instance>,
    instances: &[Instance],
    start: u32,
    end: u32,
    ready: &std::ops::Range<u32>,
) {
    let (spans, count) = quad_spans(start, end, ready);
    for &(span_start, span_end, ready_letters) in &spans[..count] {
        let staged_start = staged.len() as u32;
        staged.extend_from_slice(&instances[span_start as usize..span_end as usize]);
        let staged_end = staged.len() as u32;
        if let Some(RenderOp::Quads {
            source: QuadSource::Staged,
            ready,
            start: _,
            end,
            ..
        }) = out.last_mut()
        {
            if *ready == ready_letters && *end == staged_start {
                *end = staged_end;
                continue;
            }
        }
        out.push(RenderOp::Quads {
            order: span_start,
            source: QuadSource::Staged,
            ready: ready_letters,
            start: staged_start,
            end: staged_end,
        });
    }
}

fn create_batch_vertex_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rbviewer batch vertices"),
        size: (capacity * size_of::<crate::animation::Vertex>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_instance_staging_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rbviewer staged instances"),
        size: (capacity * size_of::<GpuInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

async fn request_adapter(
    instance: &wgpu::Instance,
    surface: &wgpu::Surface<'_>,
) -> Result<wgpu::Adapter, wgpu::RequestAdapterError> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(surface),
            force_fallback_adapter: false,
            ..Default::default()
        })
        .await
}

fn create_white_texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Texture {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rbviewer white"),
        size: wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &[255u8, 255, 255, 255],
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4),
            rows_per_image: Some(1),
        },
        wgpu::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
    );
    texture
}

/// Independent letter sheets remain addressable when a partial skin replaces the playfield atlas.
fn lettering_view(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    srgb: bool,
    label: &str,
    png: &[u8],
    [width, height]: [u32; 2],
) -> wgpu::TextureView {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .expect(label);
    let mut pixels = vec![0; (width * height * 4) as usize];
    let info = reader.next_frame(&mut pixels).expect(label);
    assert_eq!(
        (info.width, info.height, info.buffer_size()),
        (width, height, pixels.len())
    );
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: if srgb {
                    wgpu::TextureFormat::Rgba8UnormSrgb
                } else {
                    wgpu::TextureFormat::Rgba8Unorm
                },
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &pixels,
        )
        .create_view(&Default::default())
}

fn create_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    globals: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
    texture_view: &wgpu::TextureView,
    lettering: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("rbviewer globals"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(texture_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(lettering),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// Steps since the bigbang hit that drives the HUD shake. Negative when the switch is
/// off or no local bigbang was hit yet, which `HudSwing::at` reads as the rest pose.
fn shake_tick(enabled: bool, hit_age: Option<i32>) -> i32 {
    hit_age.filter(|_| enabled).unwrap_or(-1)
}

#[cfg(test)]
mod shake_tests {
    use super::shake_tick;
    use crate::animation::HudSwing;

    #[test]
    fn a_disabled_switch_keeps_the_hud_at_rest_whatever_the_scene_reports() {
        assert_eq!(shake_tick(true, Some(4)), 4);
        assert_eq!(shake_tick(false, Some(4)), -1);
        assert_eq!(shake_tick(true, None), -1);
        assert_eq!(shake_tick(false, None), -1);
        assert_eq!(HudSwing::builtin().at(shake_tick(false, Some(4))), 384.0);
        assert_eq!(HudSwing::builtin().at(shake_tick(true, Some(4))), 344.0);
    }
}

#[cfg(test)]
mod danger_tests {
    use super::DangerState;

    #[test]
    fn danger_ramps_in_and_out_over_twenty_stage_ticks() {
        let mut state = DangerState::default();
        assert_eq!(state.advance(0, false), (0.0, 0.0));
        // HP reaches 30%: the show callback starts at step 0, the effect layer is full.
        assert_eq!(state.advance(1, true), (0.0, 1.0));
        assert_eq!(state.advance(2, true), (0.05, 1.0));
        for tick in 3..=21 {
            state.advance(tick, true);
        }
        assert_eq!(state.advance(22, true), (1.0, 1.0));
        // HP recovers: the hide callback ramps both layers over 20 steps.
        assert_eq!(state.advance(23, false), (1.0, 1.0));
        assert_eq!(state.advance(24, false), (0.95, 0.95));
        for tick in 25..=43 {
            state.advance(tick, false);
        }
        assert_eq!(state.advance(44, false), (0.0, 0.0));
        // Repeated render calls for the same stage tick never advance the ramp.
        let shown = state.advance(50, true);
        assert_eq!(state.advance(50, true), shown);
        assert_eq!(shown, (0.0, 1.0));
    }

    #[test]
    fn danger_restarts_the_ramp_when_the_life_drops_again() {
        let mut state = DangerState::default();
        for tick in 0..=25 {
            state.advance(tick, true);
        }
        assert_eq!(state.alpha(), (1.0, 1.0));
        for tick in 26..=30 {
            state.advance(tick, false);
        }
        assert!(state.alpha().0 < 1.0);
        assert_eq!(state.advance(31, true), (0.0, 1.0));
    }
}

#[cfg(test)]
mod animation_batch_tests {
    use super::{
        animation_run_end, coalesce_quads, push_transformed_vertices, stage_quad_splits, Instance,
        QuadSource, RenderOp,
    };
    use crate::animation::{Blend, Role, Vertex};
    use bytemuck::Zeroable;

    fn instance(animation_id: u32, animation_tick: i32) -> Instance {
        Instance {
            animation_id,
            animation_tick,
            ..Instance::zeroed()
        }
    }

    fn sampled_key(tick: i32) -> (usize, usize) {
        if tick < 2 {
            (0, 2)
        } else {
            (2, 6)
        }
    }

    #[test]
    fn batch_scan_groups_contiguous_equal_sampled_frames() {
        let role = Role::HoldLoop as u32;
        let instances = [instance(role, 0), instance(role, 1), instance(role, 2)];
        assert_eq!(animation_run_end(&instances, 0, (0, 2), sampled_key), 2);
    }

    #[test]
    fn batch_scan_stops_at_role_changes_and_ordinary_quads() {
        let first = instance(Role::HoldLoop as u32, 0);
        let cases = [
            (
                [
                    first,
                    instance(Role::HoldLoop as u32, 1),
                    instance(Role::SwitchHeadOn as u32, 0),
                ],
                2,
            ),
            (
                [first, instance(Role::HoldLoop as u32, 1), instance(0, 0)],
                2,
            ),
        ];
        for (instances, expected) in cases {
            assert_eq!(
                animation_run_end(&instances, 0, (0, 2), sampled_key),
                expected
            );
        }
    }

    #[test]
    fn batch_transform_matches_the_instanced_shader() {
        let instance = Instance {
            center: [100.0, 200.0],
            half: [2.0, 3.0],
            color: [0.0, 0.0, 0.0, 0.5],
            rotation_sin: 0.6,
            rotation_cos: 0.8,
            ..Instance::zeroed()
        };
        let source = [Vertex {
            position: [1.0, -1.0],
            uv: [0.25, 0.75],
            mult: [0.1, 0.2, 0.3, 0.4],
            add: [0.5, 0.6, 0.7, 0.8],
            w: 1.5,
        }];
        let mut out = Vec::new();
        push_transformed_vertices(&mut out, &source, &instance);
        assert_eq!(out.len(), 1);
        // rotation * (vertex * extent), with the shader's column-major matrix.
        let x = 2.0;
        let y = -3.0;
        assert!((out[0].position[0] - (100.0 + 0.8 * x + 0.6 * y)).abs() < 1e-4);
        assert!((out[0].position[1] - (200.0 - 0.6 * x + 0.8 * y)).abs() < 1e-4);
        assert_eq!(out[0].uv, [0.25, 0.75]);
        assert_eq!(out[0].mult, [0.1, 0.2, 0.3, 0.2]);
        assert_eq!(out[0].add, [0.5, 0.6, 0.7, 0.4]);
        assert_eq!(out[0].w, 1.5);
    }

    #[test]
    fn render_ops_keep_ordinary_ranges_before_animation_at_the_same_index() {
        let quads = RenderOp::Quads {
            order: 4,
            source: QuadSource::Instances,
            ready: false,
            start: 0,
            end: 4,
        };
        let batch = RenderOp::Batch {
            order: 4,
            rank: 0,
            role: Role::HoldLoop as u32,
            group: 0,
            blend: Blend::Add,
            vertices: 0..0,
        };
        let later_group = RenderOp::Batch {
            order: 4,
            rank: 0,
            role: Role::HoldLoop as u32,
            group: 1,
            blend: Blend::Normal,
            vertices: 0..0,
        };
        assert!(quads.key() < batch.key());
        assert!(batch.key() < later_group.key());
    }

    fn centered_instance(x: f32) -> Instance {
        Instance {
            center: [x, 0.0],
            ..Instance::zeroed()
        }
    }

    #[test]
    fn staged_ordinary_ranges_merge_in_draw_order_and_split_at_ready() {
        let instances: Vec<_> = (0..6).map(|x| centered_instance(x as f32)).collect();
        let ready = 1..5;
        let mut staged = Vec::new();
        let mut ops = Vec::new();
        stage_quad_splits(&mut ops, &mut staged, &instances, 0, 2, &ready);
        stage_quad_splits(&mut ops, &mut staged, &instances, 4, 6, &ready);
        assert_eq!(
            staged
                .iter()
                .map(|instance| instance.center[0])
                .collect::<Vec<_>>(),
            [0.0, 1.0, 4.0, 5.0]
        );
        assert_eq!(ops.len(), 3);
        assert!(matches!(
            ops[0],
            RenderOp::Quads {
                source: QuadSource::Staged,
                ready: false,
                start: 0,
                end: 1,
                ..
            }
        ));
        assert!(matches!(
            ops[1],
            RenderOp::Quads {
                source: QuadSource::Staged,
                ready: true,
                start: 1,
                end: 3,
                ..
            }
        ));
        assert!(matches!(
            ops[2],
            RenderOp::Quads {
                source: QuadSource::Staged,
                ready: false,
                start: 3,
                end: 4,
                ..
            }
        ));
    }

    #[test]
    fn an_animation_batch_keeps_staged_ordinary_ranges_separate() {
        let instances: Vec<_> = (0..6).map(|x| centered_instance(x as f32)).collect();
        let mut staged = Vec::new();
        let mut ops = Vec::new();
        stage_quad_splits(&mut ops, &mut staged, &instances, 0, 2, &(0..0));
        ops.push(RenderOp::Batch {
            order: 2,
            rank: 0,
            role: Role::HoldLoop as u32,
            group: 0,
            blend: Blend::Add,
            vertices: 0..0,
        });
        stage_quad_splits(&mut ops, &mut staged, &instances, 4, 6, &(0..0));
        assert_eq!(ops.len(), 3);
        assert!(matches!(
            ops[0],
            RenderOp::Quads {
                start: 0,
                end: 2,
                ..
            }
        ));
        assert!(matches!(ops[1], RenderOp::Batch { .. }));
        assert!(matches!(
            ops[2],
            RenderOp::Quads {
                start: 2,
                end: 4,
                ..
            }
        ));
    }

    #[test]
    fn adjacent_ordinary_ops_share_one_staged_draw_but_batches_are_barriers() {
        let instances: Vec<_> = (0..10).map(|x| centered_instance(x as f32)).collect();
        let mut ops = vec![
            RenderOp::Quads {
                order: 0,
                source: QuadSource::Instances,
                ready: false,
                start: 0,
                end: 2,
            },
            RenderOp::Quads {
                order: 2,
                source: QuadSource::Instances,
                ready: false,
                start: 3,
                end: 4,
            },
            RenderOp::Quads {
                order: 4,
                source: QuadSource::Instances,
                ready: false,
                start: 5,
                end: 6,
            },
            RenderOp::Batch {
                order: 6,
                rank: 0,
                role: Role::HoldLoop as u32,
                group: 0,
                blend: Blend::Add,
                vertices: 0..0,
            },
            RenderOp::Quads {
                order: 7,
                source: QuadSource::Instances,
                ready: false,
                start: 7,
                end: 8,
            },
            RenderOp::Quads {
                order: 9,
                source: QuadSource::Instances,
                ready: false,
                start: 9,
                end: 10,
            },
        ];
        let mut staged = Vec::new();
        let mut out = Vec::new();
        coalesce_quads(&mut ops, &instances, &(0..0), &mut staged, &mut out);
        assert_eq!(out.len(), 3);
        assert!(matches!(
            out[0],
            RenderOp::Quads {
                source: QuadSource::Staged,
                start: 0,
                end: 4,
                ..
            }
        ));
        assert!(matches!(out[1], RenderOp::Batch { .. }));
        assert!(matches!(
            out[2],
            RenderOp::Quads {
                source: QuadSource::Staged,
                start: 4,
                end: 6,
                ..
            }
        ));
        assert_eq!(
            staged
                .iter()
                .map(|instance| instance.center[0])
                .collect::<Vec<_>>(),
            [0.0, 1.0, 3.0, 5.0, 7.0, 9.0]
        );
    }
}
