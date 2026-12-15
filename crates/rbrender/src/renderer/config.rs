use super::*;

impl Renderer {
    /// Object size factor from the customize slider. The arcade slider runs -3 (MINI) to +1
    /// (MAX); the exact curve is not documented, the viewer uses a linear 10% per step.
    pub fn set_object_scale(&mut self, scale: f32) {
        if scale.is_finite() && scale > 0.1 {
            self.object_scale = scale;
        }
    }

    pub fn set_hit_styles(&mut self, lower: HitStyle, upper: HitStyle) {
        self.alternate_hits = [lower, upper];
    }

    /// Stage background movie index (`gmbg_00..02`); `u32::MAX` means none (plain panel).
    pub fn set_background_style(&mut self, style: u32) {
        self.background_style = style;
    }

    /// Stage frame movie index (`gmframe_00..05`); `u32::MAX` means no frame overlay.
    pub fn set_frame_style(&mut self, style: u32) {
        self.frame_style = style;
    }

    pub fn set_multi_fx(&mut self, multi_fx: MultiFx) {
        self.multi_fx = multi_fx;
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
        self.set_half_palette(
            if lower_red {
                Palette::Blue
            } else {
                Palette::Red
            },
            if lower_red {
                Palette::Red
            } else {
                Palette::Blue
            },
        );
    }

    /// Select the chart palette shown on each screen half.
    pub fn set_half_palette(&mut self, upper: Palette, lower: Palette) {
        self.half_red = (upper.is_red(), lower.is_red());
    }

    /// Simultaneous-beam color; `None` hides the beam. See `VisualStyle::beam_color`.
    pub fn set_beam_color(&mut self, color: Option<[f32; 3]>) {
        self.beam_color = color;
    }

    pub fn set_lane_guide(&mut self, state: FeatureState) {
        self.lane_guide = state.is_enabled();
    }

    pub fn set_playfield_decor(&mut self, state: FeatureState) {
        self.playfield_decor = state;
    }

    /// Show the fixed touch-judgement zones (product extension).
    pub fn set_judge_area_overlay(&mut self, state: FeatureState) {
        self.judge_area_overlay = state.is_enabled();
    }

    /// Switch of the bigbang HUD shake, the arcade's customize page 4 option.
    pub fn set_bigbang_shake(&mut self, state: FeatureState) {
        self.bigbang_shake = state;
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
    pub fn score_rows(&self, unbroken: UnbrokenState) -> (bool, bool) {
        self.skin
            .as_ref()
            .filter(|_| self.skin_enabled)
            .map_or((false, false), |skin| {
                skin.score_panel.local_rows(
                    if self.half_red.1 {
                        Palette::Red
                    } else {
                        Palette::Blue
                    },
                    unbroken,
                )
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

        let format = if self.surface_srgb.is_srgb() {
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

    pub fn set_skin_enabled(&mut self, state: FeatureState) {
        let enabled = state.is_enabled();
        if self.skin.is_some() && self.skin_enabled != enabled {
            self.skin_enabled = enabled;
            self.background_cache.invalidate_upload();
        }
    }

    fn install_swing(&mut self, assets: &crate::animation::AnimationAssets, layer_count: usize) {
        if let Some(swing) = &assets.hud_swing {
            self.hud_swing.clone_from(swing);
        }
        if let Some(swing) = &assets.hard_hud_swing {
            self.hard_hud_swing.clone_from(swing);
        }
        if let Some(swing) = &assets.hard_bar_swing {
            self.hard_bar_swing.clone_from(swing);
        }
        if layer_count != 0 && self.animation_pipelines.is_none() {
            self.animation_pipelines = Some(animation::pipelines(self));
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
        self.install_swing(assets, layers.len());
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
        self.install_swing(assets, layers.len());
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
        let target = self.warmup_target.get_or_insert_with(|| {
            self.device.create_texture(&wgpu::TextureDescriptor {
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
            })
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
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

    pub fn set_animations_enabled(&mut self, state: FeatureState) {
        self.animations_enabled = state.is_enabled();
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
}
