use crate::animation::{
    AnimationAssets, AnimationFrames, AnimationImage, Blend, Draw, Role, Vertex,
};
use std::collections::{hash_map::Entry, BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;
use wgpu::util::DeviceExt;

// The discriminants of the drawable modes index this table.
const MODES: [Blend; 8] = [
    Blend::Normal,
    Blend::Add,
    Blend::Multiply,
    Blend::DoubleProduct,
    Blend::ReverseSubtract,
    Blend::Lighten,
    Blend::Darken,
    Blend::Exclusion,
];
pub(super) type Pipelines = [wgpu::RenderPipeline; MODES.len()];

const ATLAS_BORDER: u32 = 1;
/// A single role atlas is capped well below common 8K texture limits. Roles above it keep the
/// existing per-image path rather than spilling into a second bind group.
const ATLAS_PIXEL_BUDGET: u64 = 16 * 1024 * 1024;
const WHITE_PIXEL: [u8; 4] = [255; 4];

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum AtlasKey {
    Image(usize),
    White,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct AtlasRegion {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

struct AtlasInput<'a> {
    key: AtlasKey,
    width: u32,
    height: u32,
    pixels: &'a [u8],
}

struct AtlasPlan {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    regions: BTreeMap<AtlasKey, AtlasRegion>,
}

struct AtlasBuild {
    vertices: Vec<Vertex>,
    draws: Vec<Draw>,
    frames: BTreeMap<(usize, usize), Range<usize>>,
    plan: AtlasPlan,
}

pub(super) struct AtlasLayer {
    pub(super) bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    /// Remapped CPU vertices kept for frame-coherent batching.
    pub(super) source_vertices: Vec<Vertex>,
    pub(super) draws: Vec<Draw>,
    pub(super) frame_ranges: BTreeMap<(usize, usize), Range<usize>>,
}

pub(super) struct AnimationLayer {
    frame_textures: BTreeMap<crate::animation::FrameSlot, Vec<usize>>,
    pub origin: [f32; 2],
    textures: Vec<wgpu::BindGroup>,
    vertices: wgpu::Buffer,
    draws: Vec<Draw>,
    pub(super) frames: AnimationFrames,
    pub size: [f32; 2],
    pub(super) atlas: Option<AtlasLayer>,
}

impl AnimationLayer {
    /// Visit every texture bind group this layer can draw with, for pipeline warm-up.
    pub(super) fn for_each_bind_group(&self, mut visit: impl FnMut(&wgpu::BindGroup)) {
        if let Some(atlas) = &self.atlas {
            visit(&atlas.bind_group);
        }
        for texture in &self.textures {
            visit(texture);
        }
    }
}

fn ceil_sqrt(value: u64) -> u64 {
    let root = value.isqrt();
    if root * root == value {
        root
    } else {
        root + 1
    }
}

/// Shelf-pack images into one atlas, replicating one border texel on every side. The interior
/// UVs map through `AtlasRegion`; the border keeps linear filtering equal to clamp-to-edge.
fn pack_atlas(inputs: &[AtlasInput<'_>], max_dimension: u32, max_pixels: u64) -> Option<AtlasPlan> {
    if inputs.is_empty() || max_dimension <= 2 * ATLAS_BORDER {
        return None;
    }
    let mut cells = Vec::with_capacity(inputs.len());
    let mut area = 0u64;
    let mut widest = 0u32;
    for input in inputs {
        if input.width == 0
            || input.height == 0
            || u64::from(input.width) * u64::from(input.height) * 4 != input.pixels.len() as u64
        {
            return None;
        }
        let cell_width = input.width.checked_add(2 * ATLAS_BORDER)?;
        let cell_height = input.height.checked_add(2 * ATLAS_BORDER)?;
        if cell_width > max_dimension || cell_height > max_dimension {
            return None;
        }
        area = area.checked_add(u64::from(cell_width) * u64::from(cell_height))?;
        widest = widest.max(cell_width);
        cells.push((input, cell_width, cell_height));
    }
    cells.sort_by(|left, right| {
        right
            .2
            .cmp(&left.2)
            .then_with(|| right.1.cmp(&left.1))
            .then_with(|| left.0.key.cmp(&right.0.key))
    });

    let target =
        u32::try_from(ceil_sqrt(area).min(u64::from(max_dimension))).unwrap_or(max_dimension);
    let width = widest.max(target);
    let (mut x, mut y, mut shelf_height) = (0u32, 0u32, 0u32);
    let mut regions = BTreeMap::new();
    for (input, cell_width, cell_height) in cells {
        if x.checked_add(cell_width)? > width {
            y = y.checked_add(shelf_height)?;
            x = 0;
            shelf_height = 0;
        }
        if x.checked_add(cell_width)? > width {
            return None;
        }
        let region = AtlasRegion {
            x: x + ATLAS_BORDER,
            y: y + ATLAS_BORDER,
            width: input.width,
            height: input.height,
        };
        if regions.insert(input.key, region).is_some() {
            return None;
        }
        x += cell_width;
        shelf_height = shelf_height.max(cell_height);
    }
    let height = y.checked_add(shelf_height)?;
    if height > max_dimension || u64::from(width) * u64::from(height) > max_pixels {
        return None;
    }

    let mut pixels = vec![0u8; usize::try_from(u64::from(width) * u64::from(height) * 4).ok()?];
    for input in inputs {
        let region = regions.get(&input.key).copied()?;
        let origin_x = region.x - ATLAS_BORDER;
        let origin_y = region.y - ATLAS_BORDER;
        for py in 0..region.height + 2 * ATLAS_BORDER {
            let source_y = py.saturating_sub(ATLAS_BORDER).min(region.height - 1);
            for px in 0..region.width + 2 * ATLAS_BORDER {
                let source_x = px.saturating_sub(ATLAS_BORDER).min(region.width - 1);
                let source = ((source_y * region.width + source_x) * 4) as usize;
                let destination = (((origin_y + py) * width + origin_x + px) * 4) as usize;
                pixels[destination..destination + 4]
                    .copy_from_slice(&input.pixels[source..source + 4]);
            }
        }
    }
    Some(AtlasPlan {
        width,
        height,
        pixels,
        regions,
    })
}

fn atlas_uv(region: AtlasRegion, atlas: (u32, u32), uv: [f32; 2]) -> [f32; 2] {
    [
        (region.x as f32 + uv[0] * region.width as f32) / atlas.0 as f32,
        (region.y as f32 + uv[1] * region.height as f32) / atlas.1 as f32,
    ]
}

fn build_atlas(
    vertices: &[Vertex],
    draws: &[Draw],
    frame_ranges: &[Range<usize>],
    images: &[Arc<AnimationImage>],
    max_dimension: u32,
    max_pixels: u64,
) -> Option<AtlasBuild> {
    if draws.iter().any(|draw| draw.frame_slot.is_some()) {
        return None;
    }
    let mut frames = BTreeMap::new();
    for range in frame_ranges {
        if range.start > range.end || range.end > draws.len() {
            return None;
        }
        frames
            .entry((range.start, range.end))
            .or_insert_with(|| range.clone());
    }
    if frames.is_empty() {
        return None;
    }

    let mut used = BTreeSet::new();
    for &(start, end) in frames.keys() {
        for draw in &draws[start..end] {
            if draw.vertices.start == draw.vertices.end {
                continue;
            }
            let first = draw.vertices.start as usize;
            let last = draw.vertices.end as usize;
            if first > last || last > vertices.len() {
                return None;
            }
            for vertex in &vertices[first..last] {
                if !vertex
                    .uv
                    .iter()
                    .all(|coordinate| coordinate.is_finite() && (0.0..=1.0).contains(coordinate))
                {
                    return None;
                }
            }
            match draw.texture {
                Some(index) if index < images.len() => {
                    used.insert(AtlasKey::Image(index));
                }
                Some(_) => return None,
                None => {
                    used.insert(AtlasKey::White);
                }
            }
        }
    }
    if used.is_empty() {
        return None;
    }

    let mut inputs = Vec::with_capacity(used.len());
    for key in used {
        match key {
            AtlasKey::Image(index) => {
                let image = &images[index];
                inputs.push(AtlasInput {
                    key,
                    width: image.width,
                    height: image.height,
                    pixels: &image.pixels,
                });
            }
            AtlasKey::White => inputs.push(AtlasInput {
                key,
                width: 1,
                height: 1,
                pixels: &WHITE_PIXEL,
            }),
        }
    }
    let plan = pack_atlas(&inputs, max_dimension, max_pixels)?;
    let mut remapped = vertices.to_vec();
    let mut atlas_draws: Vec<Draw> = Vec::new();
    let mut mapped_frames = BTreeMap::new();
    let mut remapped_draws = vec![false; draws.len()];
    for &(start, end) in frames.keys() {
        let first = atlas_draws.len();
        let mut blend = Blend::Normal;
        for (offset, draw) in draws[start..end].iter().enumerate() {
            if !matches!(draw.blend, Blend::KeepPrevious) {
                blend = draw.blend;
            }
            if draw.vertices.start == draw.vertices.end {
                continue;
            }
            let key = match draw.texture {
                Some(texture) => AtlasKey::Image(texture),
                None => AtlasKey::White,
            };
            let region = *plan.regions.get(&key)?;
            let index = start + offset;
            if !remapped_draws[index] {
                let first_vertex = draw.vertices.start as usize;
                let last_vertex = draw.vertices.end as usize;
                for vertex in &mut remapped[first_vertex..last_vertex] {
                    vertex.uv = atlas_uv(region, (plan.width, plan.height), vertex.uv);
                }
                remapped_draws[index] = true;
            }
            if atlas_draws.len() > first {
                if let Some(last) = atlas_draws.last_mut() {
                    if last.blend == blend && last.vertices.end == draw.vertices.start {
                        last.vertices.end = draw.vertices.end;
                        continue;
                    }
                }
            }
            atlas_draws.push(Draw {
                vertices: draw.vertices.clone(),
                texture: None,
                frame_slot: None,
                blend,
            });
        }
        mapped_frames.insert((start, end), first..atlas_draws.len());
    }
    Some(AtlasBuild {
        vertices: remapped,
        draws: atlas_draws,
        frames: mapped_frames,
        plan,
    })
}

// The importers share each decoded image across clips in the same archive.
// Hold the corresponding GPU binding once per image during this upload. The
// assets keep every Arc alive until the cache is dropped, also on failure.
pub(super) fn upload_layers(
    renderer: &super::Renderer,
    assets: &AnimationAssets,
    include: impl Fn(crate::animation::Role) -> bool,
) -> Result<BTreeMap<u32, AnimationLayer>, String> {
    let mut layers = BTreeMap::new();
    if assets.is_empty() {
        return Ok(layers);
    }
    let device = &renderer.device;
    let nearest = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let bind = |texture: &wgpu::Texture, sampler: &wgpu::Sampler| {
        super::create_bind_group(
            device,
            &renderer.bind_group_layout,
            &renderer.globals,
            sampler,
            &texture.create_view(&Default::default()),
            &renderer.lettering,
        )
    };
    let white = bind(
        &super::create_white_texture(device, &renderer.queue),
        &nearest,
    );
    let mut images = HashMap::new();
    let mut bindings = HashMap::new();
    for (&role, asset) in assets {
        if !include(role) {
            continue;
        }
        let animation = &asset.animation;
        if animation.frame_count() == 0 || animation.textures.len() != asset.images.len() {
            return Err("invalid animation texture or frame count".into());
        }
        let linear = role.linear_filter();
        let sampler = if linear { &renderer.sampler } else { &nearest };
        let atlas = upload_atlas(renderer, role, animation, &asset.images, sampler);
        let mut textures = Vec::with_capacity(if atlas.is_some() {
            1
        } else {
            asset.images.len() + 1
        });
        // An atlas covers every frame range `sample_key` can produce, so the per-image
        // textures are dead weight on GPU memory when a role uses one. Only roles without an
        // atlas (dynamic frame slots or over-limit images) upload per-image textures.
        if atlas.is_none() {
            for image in &asset.images {
                let key = Arc::as_ptr(image);
                let texture = match images.entry(key) {
                    Entry::Occupied(entry) => entry.into_mut(),
                    Entry::Vacant(entry) => entry.insert(upload_image(renderer, image)?),
                };
                let group = bindings
                    .entry((key, linear))
                    .or_insert_with(|| bind(texture, sampler));
                textures.push(group.clone());
            }
        }
        textures.push(white.clone());
        let contents = bytemuck::cast_slice(&animation.vertices);
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("AFP frames"),
            contents: if contents.is_empty() {
                &[0; 4]
            } else {
                contents
            },
            usage: wgpu::BufferUsages::VERTEX,
        });
        layers.insert(
            role as u32,
            AnimationLayer {
                frame_textures: animation.frame_textures.clone(),
                origin: animation.origin,
                textures,
                vertices,
                draws: animation.draws.clone(),
                frames: animation.frames.clone(),
                size: animation.size,
                atlas,
            },
        );
    }
    Ok(layers)
}

pub(super) fn upload_preview(
    renderer: &super::Renderer,
    animation: &crate::animation::Animation,
    images: &[Arc<AnimationImage>],
    linear: bool,
) -> Result<AnimationLayer, String> {
    if animation.frame_count() == 0 || animation.textures.len() != images.len() {
        return Err("invalid animation texture or frame count".into());
    }
    let device = &renderer.device;
    let nearest = device.create_sampler(&wgpu::SamplerDescriptor::default());
    let sampler = if linear { &renderer.sampler } else { &nearest };
    let bind = |texture: &wgpu::Texture| {
        super::create_bind_group(
            device,
            &renderer.bind_group_layout,
            &renderer.globals,
            sampler,
            &texture.create_view(&Default::default()),
            &renderer.lettering,
        )
    };
    let mut textures = Vec::with_capacity(images.len() + 1);
    for image in images {
        textures.push(bind(&upload_image(renderer, image)?));
    }
    textures.push(bind(&super::create_white_texture(device, &renderer.queue)));
    let contents = bytemuck::cast_slice(&animation.vertices);
    let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("AFP preview frames"),
        contents: if contents.is_empty() {
            &[0; 4]
        } else {
            contents
        },
        usage: wgpu::BufferUsages::VERTEX,
    });
    Ok(AnimationLayer {
        frame_textures: animation.frame_textures.clone(),
        origin: animation.origin,
        textures,
        vertices,
        draws: animation.draws.clone(),
        frames: animation.frames.clone(),
        size: animation.size,
        atlas: None,
    })
}

fn upload_image(
    renderer: &super::Renderer,
    image: &AnimationImage,
) -> Result<wgpu::Texture, String> {
    let limit = renderer.device.limits().max_texture_dimension_2d;
    if image.width == 0
        || image.height == 0
        || image.width > limit
        || image.height > limit
        || u64::from(image.width) * u64::from(image.height) * 4 != image.pixels.len() as u64
    {
        return Err("invalid animation texture dimensions".into());
    }
    Ok(renderer.device.create_texture_with_data(
        &renderer.queue,
        &wgpu::TextureDescriptor {
            label: Some("AFP image"),
            size: wgpu::Extent3d {
                width: image.width,
                height: image.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if renderer.surface_srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &image.pixels,
    ))
}

fn upload_atlas(
    renderer: &super::Renderer,
    role: Role,
    animation: &crate::animation::Animation,
    images: &[Arc<AnimationImage>],
    sampler: &wgpu::Sampler,
) -> Option<AtlasLayer> {
    if !animation.frame_textures.is_empty() {
        log::debug!("AFP role {role:?}: per-image draws (dynamic frame slots)");
        return None;
    }
    let ranges: Vec<Range<usize>> = animation.frames.frame_ranges().cloned().collect();
    let build = match build_atlas(
        &animation.vertices,
        &animation.draws,
        &ranges,
        images,
        renderer.device.limits().max_texture_dimension_2d,
        ATLAS_PIXEL_BUDGET,
    ) {
        Some(build) => build,
        None => {
            log::debug!("AFP role {role:?}: per-image draws (atlas unsupported or over limits)");
            return None;
        }
    };
    let texture = renderer.device.create_texture_with_data(
        &renderer.queue,
        &wgpu::TextureDescriptor {
            label: Some("AFP atlas"),
            size: wgpu::Extent3d {
                width: build.plan.width,
                height: build.plan.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if renderer.surface_srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &build.plan.pixels,
    );
    let bind_group = super::create_bind_group(
        &renderer.device,
        &renderer.bind_group_layout,
        &renderer.globals,
        sampler,
        &texture.create_view(&Default::default()),
        &renderer.lettering,
    );
    let contents = bytemuck::cast_slice(&build.vertices);
    let vertices = renderer
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("AFP atlas frames"),
            contents: if contents.is_empty() {
                &[0; 4]
            } else {
                contents
            },
            usage: wgpu::BufferUsages::VERTEX,
        });
    log::debug!(
        "AFP atlas {role:?}: {}x{} px, {} regions, {} draws in {} frames -> {} draws",
        build.plan.width,
        build.plan.height,
        build.plan.regions.len(),
        animation.draws.len(),
        build.frames.len(),
        build.draws.len(),
    );
    Some(AtlasLayer {
        bind_group,
        vertices,
        source_vertices: build.vertices,
        draws: build.draws,
        frame_ranges: build.frames,
    })
}

impl AnimationLayer {
    pub fn duration(&self) -> usize {
        self.frames.len()
    }

    pub fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &Pipelines,
        tick: i32,
        colors: (bool, bool),
        difficulty: rbviewer_core::Difficulty,
    ) {
        self.draw_instances(pass, pipelines, tick, colors, difficulty, 0..1);
    }

    /// Stable `(start, end)` of the authored draw list sampled for `tick`.
    pub(super) fn sample_key(&self, tick: i32) -> (usize, usize) {
        self.frames.sample_key(tick)
    }

    /// Draw the same authored frame for a contiguous run of instance-buffer slots.
    pub fn draw_instances(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &Pipelines,
        tick: i32,
        colors: (bool, bool),
        difficulty: rbviewer_core::Difficulty,
        instances: std::ops::Range<u32>,
    ) {
        let sampled = self.sample_key(tick);
        self.draw_sampled_instances(pass, pipelines, sampled, colors, difficulty, instances);
    }

    /// Draw an already sampled authored frame for a contiguous run of instance-buffer slots.
    pub(super) fn draw_sampled_instances(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipelines: &Pipelines,
        sampled: (usize, usize),
        colors: (bool, bool),
        difficulty: rbviewer_core::Difficulty,
        instances: std::ops::Range<u32>,
    ) {
        if let Some(atlas) = &self.atlas {
            if let Some(range) = atlas.frame_ranges.get(&sampled) {
                let draws = &atlas.draws[range.clone()];
                if !draws.is_empty() {
                    pass.set_vertex_buffer(0, atlas.vertices.slice(..));
                    pass.set_bind_group(0, &atlas.bind_group, &[]);
                    let mut pipeline = None;
                    for draw in draws {
                        let mode = draw.blend as usize;
                        debug_assert!(mode < MODES.len(), "atlas draws keep a concrete blend");
                        if pipeline != Some(mode) {
                            pass.set_pipeline(&pipelines[mode]);
                            pipeline = Some(mode);
                        }
                        pass.draw(draw.vertices.clone(), instances.clone());
                    }
                }
                return;
            }
        }
        let mut blend = Blend::Normal;
        let mut active = None;
        let mut pending = 0..0;
        for draw in &self.draws[sampled.0..sampled.1] {
            let texture = if let Some(slot) = draw.frame_slot {
                let Some(i) = slot.variant(colors, difficulty) else {
                    continue;
                };
                self.frame_textures[&slot][i]
            } else {
                draw.texture.unwrap_or(self.textures.len() - 1)
            };
            let Some(group) = self.textures.get(texture) else {
                continue;
            };
            if !matches!(draw.blend, Blend::KeepPrevious) {
                blend = draw.blend;
            }
            let state = (blend as usize, texture);
            if active == Some(state) && pending.end == draw.vertices.start {
                pending.end = draw.vertices.end;
                continue;
            }
            if let Some((pipeline, image)) = active {
                pass.draw(pending, instances.clone());
                if pipeline != state.0 {
                    pass.set_pipeline(&pipelines[state.0]);
                }
                if image != texture {
                    pass.set_bind_group(0, group, &[]);
                }
            } else {
                pass.set_vertex_buffer(0, self.vertices.slice(..));
                pass.set_pipeline(&pipelines[state.0]);
                pass.set_bind_group(0, group, &[]);
            }
            active = Some(state);
            pending = draw.vertices.clone();
        }
        if active.is_some() {
            pass.draw(pending, instances);
        }
    }
}

pub(super) fn pipelines(renderer: &super::Renderer) -> Pipelines {
    use wgpu::*;
    let device = &renderer.device;
    let shader = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("AFP triangles"),
        source: ShaderSource::Wgsl(include_str!("../animation.wgsl").into()),
    });
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("AFP layers"),
        bind_group_layouts: &[Some(&renderer.bind_group_layout)],
        immediate_size: 0,
    });
    use BlendFactor::{Dst, One, OneMinusDst, OneMinusSrc, OneMinusSrcAlpha, Src, SrcAlpha, Zero};
    use BlendOperation::{Add, Max, Min, ReverseSubtract};
    MODES.map(|mode| {
        let (src_factor, dst_factor, operation) = match mode {
            Blend::Normal => (SrcAlpha, OneMinusSrcAlpha, Add),
            Blend::Add => (SrcAlpha, One, Add),
            Blend::Multiply => (Zero, Src, Add),
            Blend::DoubleProduct => (Dst, Src, Add),
            Blend::ReverseSubtract => (SrcAlpha, One, ReverseSubtract),
            Blend::Lighten => (One, One, Max),
            Blend::Darken => (One, One, Min),
            Blend::Exclusion => (OneMinusDst, OneMinusSrc, Add),
            Blend::KeepPrevious => unreachable!("retains the active pipeline"),
        };
        let blend = BlendState {
            color: BlendComponent { src_factor, dst_factor, operation },
            alpha: BlendComponent::OVER,
        };
        let fragment = if matches!(mode, Blend::Multiply) { "fs_multiply" } else { "fs_main" };
        let buffers = [
            Some(VertexBufferLayout { array_stride: size_of::<Vertex>() as u64, step_mode: VertexStepMode::Vertex,
                attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32] }),
            Some(VertexBufferLayout { array_stride: size_of::<super::instance_buffer::GpuInstance>() as u64, step_mode: VertexStepMode::Instance,
                attributes: &[
                    VertexAttribute { shader_location: 4, offset: std::mem::offset_of!(super::instance_buffer::GpuInstance, placement) as u64, format: VertexFormat::Float32x4 },
                    VertexAttribute { shader_location: 5, offset: std::mem::offset_of!(super::instance_buffer::GpuInstance, color_bounds) as u64, format: VertexFormat::Uint32x4 },
                    VertexAttribute { shader_location: 6, offset: std::mem::offset_of!(super::instance_buffer::GpuInstance, radius_transform) as u64, format: VertexFormat::Uint32x3 },
                ] }),
        ];
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("AFP geometry"), layout: Some(&layout),
            vertex: VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &buffers },
            fragment: Some(FragmentState { module: &shader, entry_point: Some(fragment), compilation_options: Default::default(),
                targets: &[Some(ColorTargetState { format: renderer.config.format, blend: Some(blend), write_mask: ColorWrites::ALL })] }),
            primitive: Default::default(), multisample: Default::default(), depth_stencil: None, multiview_mask: None, cache: None,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::FrameSlot;

    fn image(width: u32, height: u32, seed: u8) -> Arc<AnimationImage> {
        let pixels = (0..width * height * 4)
            .map(|index| seed.wrapping_add(index as u8))
            .collect();
        Arc::new(AnimationImage {
            width,
            height,
            pixels,
        })
    }

    fn vertex(uv: [f32; 2]) -> Vertex {
        Vertex {
            position: [0.0; 2],
            uv,
            mult: [1.0; 4],
            add: [0.0; 4],
            w: 1.0,
        }
    }

    fn draw(start: u32, end: u32, texture: Option<usize>, blend: Blend) -> Draw {
        Draw {
            vertices: start..end,
            texture,
            frame_slot: None,
            blend,
        }
    }

    fn run_atlas(
        vertices: &[Vertex],
        draws: &[Draw],
        frames: &[Range<usize>],
        images: &[Arc<AnimationImage>],
    ) -> Option<AtlasBuild> {
        build_atlas(vertices, draws, frames, images, 4096, ATLAS_PIXEL_BUDGET)
    }

    #[test]
    fn atlas_uvs_use_the_interior_and_replicate_every_edge_texel() {
        let image = Arc::new(AnimationImage {
            width: 2,
            height: 2,
            pixels: vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        });
        let vertices = vec![vertex([0.0, 0.0]), vertex([1.0, 1.0]), vertex([0.25, 0.75])];
        let draws = [draw(0, 3, Some(0), Blend::Normal)];
        let built = run_atlas(
            &vertices,
            &draws,
            std::slice::from_ref(&(0..1)),
            std::slice::from_ref(&image),
        )
        .unwrap();
        let region = built.plan.regions[&AtlasKey::Image(0)];
        let atlas = (built.plan.width, built.plan.height);
        assert_eq!(built.vertices[0].uv, atlas_uv(region, atlas, [0.0, 0.0]));
        assert_eq!(built.vertices[1].uv, atlas_uv(region, atlas, [1.0, 1.0]));
        assert_eq!(built.vertices[2].uv, atlas_uv(region, atlas, [0.25, 0.75]));

        let pixel = |x: u32, y: u32| {
            let at = ((y * built.plan.width + x) * 4) as usize;
            let mut value = [0; 4];
            value.copy_from_slice(&built.plan.pixels[at..at + 4]);
            value
        };
        for x in region.x..region.x + region.width {
            assert_eq!(pixel(x, region.y - 1), pixel(x, region.y), "top {x}");
            assert_eq!(
                pixel(x, region.y + region.height),
                pixel(x, region.y + region.height - 1),
                "bottom {x}"
            );
        }
        for y in region.y..region.y + region.height {
            assert_eq!(pixel(region.x - 1, y), pixel(region.x, y), "left {y}");
            assert_eq!(
                pixel(region.x + region.width, y),
                pixel(region.x + region.width - 1, y),
                "right {y}"
            );
        }
        assert_eq!(pixel(region.x - 1, region.y - 1), pixel(region.x, region.y));
        assert_eq!(
            pixel(region.x + region.width, region.y + region.height),
            pixel(region.x + region.width - 1, region.y + region.height - 1)
        );
    }

    #[test]
    fn adjacent_same_blend_draws_share_one_atlas_range() {
        let images = [image(2, 2, 1), image(3, 1, 40)];
        let vertices = (0..12).map(|_| vertex([0.5, 0.5])).collect::<Vec<_>>();
        let draws = [
            draw(0, 6, Some(0), Blend::Add),
            draw(6, 12, Some(1), Blend::Add),
        ];
        let built = run_atlas(&vertices, &draws, std::slice::from_ref(&(0..2)), &images).unwrap();
        assert_eq!(built.draws.len(), 1);
        assert_eq!(built.draws[0].vertices, 0..12);
        assert_eq!(built.draws[0].blend, Blend::Add);
        assert_eq!(built.frames[&(0, 2)], 0..1);
        assert_ne!(built.vertices[0].uv, built.vertices[6].uv);
    }

    #[test]
    fn blend_changes_split_draws_and_preserve_order() {
        let images = [image(1, 1, 0), image(1, 1, 20), image(1, 1, 40)];
        let vertices = (0..9).map(|_| vertex([0.5, 0.5])).collect::<Vec<_>>();
        let draws = [
            draw(0, 3, Some(0), Blend::Add),
            draw(3, 6, Some(1), Blend::Normal),
            draw(6, 9, Some(2), Blend::Add),
        ];
        let built = run_atlas(&vertices, &draws, std::slice::from_ref(&(0..3)), &images).unwrap();
        let blends: Vec<_> = built.draws.iter().map(|draw| draw.blend).collect();
        let ranges: Vec<_> = built
            .draws
            .iter()
            .map(|draw| draw.vertices.clone())
            .collect();
        assert_eq!(blends, vec![Blend::Add, Blend::Normal, Blend::Add]);
        assert_eq!(ranges, vec![0..3, 3..6, 6..9]);
    }

    #[test]
    fn keep_previous_uses_the_frame_local_blend_then_merges() {
        let images = [image(1, 1, 1), image(1, 1, 2)];
        let vertices = (0..15).map(|_| vertex([0.5, 0.5])).collect::<Vec<_>>();
        let draws = [
            draw(0, 3, Some(0), Blend::Add),
            draw(3, 6, Some(1), Blend::KeepPrevious),
            draw(6, 9, Some(1), Blend::KeepPrevious),
            draw(9, 12, Some(0), Blend::KeepPrevious),
            draw(12, 15, Some(1), Blend::Normal),
        ];
        let built = run_atlas(&vertices, &draws, &[0..3, 3..5], &images).unwrap();
        assert_eq!(built.draws.len(), 2);
        assert_eq!(built.draws[0].vertices, 0..9);
        assert_eq!(built.draws[0].blend, Blend::Add);
        assert_eq!(built.draws[1].vertices, 9..15);
        assert_eq!(built.draws[1].blend, Blend::Normal);
        assert_eq!(built.frames[&(0, 3)], 0..1);
        assert_eq!(built.frames[&(3, 5)], 1..2);
    }

    #[test]
    fn frame_slot_draws_disable_the_atlas() {
        let vertices = vec![vertex([0.0; 2]); 3];
        let draws = [Draw {
            vertices: 0..3,
            texture: None,
            frame_slot: Some(FrameSlot::Round),
            blend: Blend::Add,
        }];
        assert!(run_atlas(&vertices, &draws, std::slice::from_ref(&(0..1)), &[]).is_none());
    }

    #[test]
    fn oversize_atlases_fall_back_whole() {
        let image = image(8, 8, 0);
        let vertices = vec![vertex([0.0; 2]); 3];
        let draws = [draw(0, 3, Some(0), Blend::Normal)];
        assert!(
            build_atlas(
                &vertices,
                &draws,
                std::slice::from_ref(&(0..1)),
                std::slice::from_ref(&image),
                8,
                ATLAS_PIXEL_BUDGET,
            )
            .is_none(),
            "a 10x10 padded cell exceeds an 8px atlas"
        );
        assert!(
            build_atlas(
                &vertices,
                &draws,
                std::slice::from_ref(&(0..1)),
                std::slice::from_ref(&image),
                4096,
                32,
            )
            .is_none(),
            "the padded atlas exceeds the pixel budget"
        );
    }

    #[test]
    fn texture_none_uses_a_white_atlas_region() {
        let vertices = vec![vertex([0.0; 2]); 3];
        let draws = [draw(0, 3, None, Blend::Normal)];
        let built = run_atlas(&vertices, &draws, std::slice::from_ref(&(0..1)), &[]).unwrap();
        let region = built.plan.regions[&AtlasKey::White];
        assert_eq!((region.width, region.height), (1, 1));
        assert!(built.plan.pixels.iter().all(|channel| *channel == 255));
        assert_eq!(
            built.vertices[0].uv,
            atlas_uv(region, (built.plan.width, built.plan.height), [0.0, 0.0])
        );
    }

    #[test]
    fn authored_frames_never_merge_across_their_boundary() {
        let vertices = (0..6).map(|_| vertex([0.5, 0.5])).collect::<Vec<_>>();
        let draws = [draw(0, 3, None, Blend::Add), draw(3, 6, None, Blend::Add)];
        let built = run_atlas(&vertices, &draws, &[0..1, 1..2], &[]).unwrap();
        assert_eq!(built.draws.len(), 2);
        assert_eq!(built.frames[&(0, 1)], 0..1);
        assert_eq!(built.frames[&(1, 2)], 1..2);
    }

    #[test]
    fn uvs_outside_the_source_image_fall_back_to_per_image_draws() {
        let image = image(1, 1, 0);
        let vertices = vec![vertex([0.0, 0.0]), vertex([1.5, 0.0]), vertex([0.0, 1.0])];
        let draws = [draw(0, 3, Some(0), Blend::Normal)];
        assert!(run_atlas(&vertices, &draws, std::slice::from_ref(&(0..1)), &[image],).is_none());
    }
}
