//! wasm-bindgen surface: one viewer object owned by JavaScript.
//!
//! The JavaScript side owns the wall/audio clock and the RAF loop. It calls `advance(time)` with
//! the authoritative play time; this module converts that to logic steps, renders the resulting
//! scene and returns JSON snapshots for the DOM overlay and the browser tests.

use log::{Level, LevelFilter, Metadata, Record};
use rbrender::Renderer;
use rbviewer_core::automatic_sfx_schedule;
use rbviewer_core::layout::playfield_to_logical;
use rbviewer_core::{
    CaptureObs, Mode, Options, Playback, PointerAction, PointerEvent, PointerTracker, Scene,
    SfxGate,
};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

pub(crate) fn js_error(message: impl Into<String>) -> JsValue {
    JsValue::from_str(&message.into())
}

/// Packed judgement-event wire format:
/// `[total, row_count, (frame, player, note_index, kind_code, grade, x, y, sfx) * row_count]`.
const PACKED_EVENTS_HEADER: usize = 2;
const PACKED_EVENT_STRIDE: usize = 8;

/// Packed automatic-SFX schedule:
/// `[row_count, (frame, player, sound_key, is_hit) * row_count]`.
const PACKED_SFX_STRIDE: usize = 4;

fn packed_event_kind(kind: &str) -> u8 {
    match kind {
        "hit" => 0,
        "head-miss" => 1,
        "tick-keep" => 2,
        "tick-miss" => 3,
        "tail-keep" => 4,
        "tail-miss" => 5,
        "point-keep" => 6,
        "point-miss" => 7,
        "auto-miss" => 8,
        other => unreachable!("unknown judgement event kind: {other}"),
    }
}

/// Forwards `log` records from `rbrender` (surface errors, device loss) to the browser console.
struct ConsoleLogger;

impl log::Log for ConsoleLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= Level::Warn
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let message = JsValue::from_str(&format!("{}: {}", record.target(), record.args()));
        match record.level() {
            Level::Error => web_sys::console::error_1(&message),
            _ => web_sys::console::warn_1(&message),
        }
    }

    fn flush(&self) {}
}

/// Creates the WebGL2 instance and canvas surface, then hands them to the shared renderer. The
/// surface step is the only part of the pipeline that is web-specific.
async fn create_renderer(canvas: HtmlCanvasElement) -> Result<Renderer, JsValue> {
    let width = canvas.width().max(1);
    let height = canvas.height().max(1);
    let mut descriptor = wgpu::InstanceDescriptor {
        backends: wgpu::Backends::GL,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    };
    // The browser compositor already orders canvas frames. GL fences only add two
    // fenceSync and three getSyncParameter calls per frame on this path.
    descriptor.backend_options.gl.fence_behavior = wgpu::GlFenceBehavior::AutoFinish;
    let instance = wgpu::Instance::new(descriptor);
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
        .map_err(|e| js_error(format!("canvas surface: {e}")))?;
    let mut renderer = Renderer::new_web(&instance, surface, width, height)
        .await
        .map_err(|e| js_error(e.to_string()))?;
    // The browser loop is the presentation clock; do not let the surface queue an extra frame.
    renderer.set_maximum_frame_latency(1);
    Ok(renderer)
}

#[derive(Clone, Copy)]
enum CaptureCoordinates {
    /// The frame-level capture already contains integer pixel coordinates.
    Pixel,
    /// The route-level capture carries float positions and needs pixel rounding for `x`/`y`.
    Float,
}

impl CaptureCoordinates {
    fn pixels(self, row: &[f64; 7]) -> (i32, i32) {
        match self {
            CaptureCoordinates::Pixel => (row[2] as i32, row[3] as i32),
            CaptureCoordinates::Float => (row[2].round() as i32, row[3].round() as i32),
        }
    }
}

fn parse_capture_rows(
    observations_json: &str,
    coordinates: CaptureCoordinates,
) -> Result<Vec<CaptureObs>, JsValue> {
    let rows: Vec<[f64; 7]> = serde_json::from_str(observations_json)
        .map_err(|e| js_error(format!("invalid capture rows: {e}")))?;
    Ok(rows
        .iter()
        .map(|row| {
            let (x, y) = coordinates.pixels(row);
            CaptureObs {
                frame: row[0] as i32,
                note: row[1] as u32,
                x,
                y,
                ax: row[2] as f32,
                ay: row[3] as f32,
                c0m: row[4],
                counter: row[5] as i32,
                judged: row[6] != 0.0,
            }
        })
        .collect())
}

#[wasm_bindgen]
pub struct Viewer {
    renderer: Renderer,
    animation_import: super::animations::Import,
    preview_import: super::preview::PreviewImport,
    card_touch: Option<rbrender::animation::CardTouch>,
    card_pitch: Option<[f32; 2]>,
    playback: Option<Playback>,
    sfx_gate: Option<SfxGate>,
    sfx_schedule: Option<Vec<f64>>,
    input: PointerTracker,
    options: Options,
    chart_name: String,
    last_scene: Option<Scene>,
    render_dirty: bool,
}

#[wasm_bindgen]
pub fn builtin_card_touch() -> String {
    serde_json::to_string(&rbrender::animation::builtin_card_touch()).unwrap()
}

#[wasm_bindgen]
pub async fn create_viewer(canvas: HtmlCanvasElement) -> Result<Viewer, JsValue> {
    console_error_panic_hook::set_once();
    let _ = log::set_boxed_logger(Box::new(ConsoleLogger))
        .map(|()| log::set_max_level(LevelFilter::Warn));
    let options = Options::default();
    let mut renderer = create_renderer(canvas).await?;
    renderer.set_player_side(options.player_side);
    let mut viewer = Viewer {
        renderer,
        animation_import: Default::default(),
        preview_import: Default::default(),
        card_touch: None,
        card_pitch: None,
        playback: None,
        sfx_gate: None,
        sfx_schedule: None,
        input: PointerTracker::new(),
        options,
        chart_name: String::new(),
        last_scene: None,
        render_dirty: true,
    };
    viewer.render();
    Ok(viewer)
}

#[wasm_bindgen]
impl Viewer {
    pub fn animation_archive(&mut self, archive: &str, json: &str) -> Result<String, JsValue> {
        self.animation_import.archive(archive, json)
    }
    pub fn animation_image(
        &mut self,
        name: String,
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    ) -> Result<(), JsValue> {
        self.animation_import.image(name, width, height, bytes)
    }
    pub fn finish_animation_archive(&mut self) -> Result<(), JsValue> {
        self.animation_import.finish_archive()
    }
    pub fn cancel_animation_import(&mut self) {
        self.animation_import = Default::default();
    }
    /// Translation of the dynamic card contents and opacity of the stationary shadow.
    pub fn card_touch_frames(&self) -> String {
        serde_json::to_string(&self.card_touch).unwrap()
    }

    pub fn card_pitch(&self) -> Vec<f32> {
        self.card_pitch.into_iter().flatten().collect()
    }

    pub fn install_animations(&mut self) -> Result<usize, JsValue> {
        let mut import = std::mem::take(&mut self.animation_import);
        let touch = import.card_touch.take();
        let pitch = import.card_pitch;
        let count = import.finish(&mut self.renderer)?;
        self.card_touch = touch;
        self.card_pitch = pitch;
        self.sync_ready_duration();
        self.render();
        Ok(count)
    }

    /// Compile one arbitrary scene from an exported `.anim.json`. The return
    /// value lists the texture names that the page must submit as PNGs before
    /// `preview_install`.
    pub fn preview_load(&mut self, json: &str, scene: &str) -> Result<String, JsValue> {
        self.preview_import.load(json, scene)
    }

    pub fn preview_image(
        &mut self,
        name: String,
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    ) -> Result<(), JsValue> {
        self.preview_import.image(name, width, height, bytes)
    }

    pub fn preview_install(&mut self, linear: bool) -> Result<String, JsValue> {
        self.preview_import.finish(&mut self.renderer, linear)
    }

    pub fn preview_cancel(&mut self) {
        self.preview_import.cancel();
        self.renderer.clear_preview();
    }

    pub fn preview_draw(&self, tick: i32) -> Result<(), JsValue> {
        self.renderer.render_preview(tick).map_err(js_error)
    }
    /// Draw on the song browser's dedicated canvas using the menu clock.
    pub fn draw_card_selection(
        &mut self,
        tick: i32,
        width: u32,
        height: u32,
    ) -> Result<(), JsValue> {
        self.renderer.resize(width, height);
        self.renderer.render_card_selection(tick).map_err(js_error)
    }
    pub fn enable_animations(&mut self, enabled: bool) {
        self.renderer.set_animations_enabled(enabled);
        self.sync_ready_duration();
        self.render();
    }
    /// Adapter/backend description, shown in the sidebar and used by the smoke test.
    pub fn backend(&self) -> String {
        self.renderer.backend().to_owned()
    }

    /// Renderer diagnostics, including recoverable surface errors and device-loss context.
    pub fn diagnostics_json(&self) -> String {
        self.renderer.diagnostics_json()
    }

    /// Parse, validate and load a community JSON chart. Returns the loaded-state JSON.
    pub fn set_chart(&mut self, text: &str, name: &str) -> Result<String, JsValue> {
        let mut playback = Playback::from_json(text, self.options).map_err(js_error)?;
        playback.set_ready_frames(self.renderer.ready_frames());
        if let Some(difficulty) = rbviewer_core::Difficulty::ALL
            .into_iter()
            .find(|diff| diff.file_name() == name)
        {
            playback.set_difficulty(difficulty);
        }
        self.input.reset();
        self.sfx_gate = SfxGate::from_playback(&playback);
        self.sfx_schedule = None;
        self.playback = Some(playback);
        self.chart_name = name.to_owned();
        self.render();
        Ok(self.loaded_json())
    }

    pub fn collection_key(&self, song: &str, chart: &str) -> String {
        rbviewer_core::CollectionRecord::chart_key(song, chart.as_bytes())
    }

    pub fn apply_collection(&mut self, json: &str, enabled: bool) -> Result<(), JsValue> {
        if let Some(play) = &mut self.playback {
            let record =
                serde_json::from_str(json).map_err(|e| js_error(format!("collection: {e}")))?;
            play.set_collection_record(&record, enabled);
            self.render();
        }
        Ok(())
    }

    pub fn completed_collection(&self) -> Option<String> {
        let mut result = rbviewer_core::CollectionRecord::default();
        result
            .merge_play(self.playback.as_ref()?)
            .then(|| serde_json::to_string(&result).unwrap())
    }

    pub fn merge_collections(&self, previous: &str, incoming: &str) -> Result<String, JsValue> {
        let parse = |text| {
            serde_json::from_str::<rbviewer_core::CollectionRecord>(text)
                .map_err(|e| js_error(format!("collection: {e}")))
        };
        let mut record = parse(previous)?;
        record.merge(&parse(incoming)?);
        Ok(serde_json::to_string(&record).unwrap())
    }

    pub fn clear_chart(&mut self) {
        self.input.reset();
        self.playback = None;
        self.sfx_gate = None;
        self.sfx_schedule = None;
        self.chart_name.clear();
        self.last_scene = None;
        self.render();
    }

    /// Change seed / player side / mode / HI-SPEED factor, keeping the current play time.
    /// `hi_speed` is the displayed ×1.0–×3.0 factor on the arcade 0.1 grid; the core maps it
    /// to the original raw level and geometry. The transport speed is separate, see `set_speed`.
    pub fn set_options(
        &mut self,
        seed: u32,
        player_side: u8,
        show_opponent: bool,
        mode: &str,
        hi_speed: f32,
    ) -> Result<String, JsValue> {
        let mode = Mode::parse(mode).ok_or_else(|| js_error(format!("unknown mode {mode}")))?;
        let options = Options {
            seed,
            player_side,
            show_opponent,
            mode,
            hi_speed,
            gauge_mode: self.options.gauge_mode,
            judge_area_percent: self.options.judge_area_percent,
        };
        options.validate().map_err(js_error)?;
        if let Some(playback) = &mut self.playback {
            playback.rebuild(options).map_err(js_error)?;
        }
        self.sfx_gate = self.playback.as_ref().and_then(SfxGate::from_playback);
        self.sfx_schedule = None;
        self.input.reset();
        self.options = options;
        self.renderer.set_player_side(player_side);
        self.render();
        Ok(self.loaded_json())
    }

    /// Select the gauge rule of the play request: `standard` (CLEAR GAUGE) or `hard`
    /// (HARD/HP HUD with DANGER). It is a play option, never derived from the difficulty.
    pub fn set_gauge_mode(&mut self, gauge: &str) -> Result<String, JsValue> {
        let gauge_mode = match gauge {
            "standard" => rbviewer_core::scene::GaugeMode::Standard,
            "hard" => rbviewer_core::scene::GaugeMode::Hard,
            other => return Err(js_error(format!("unknown gauge {other}"))),
        };
        if self.options.gauge_mode != gauge_mode {
            self.options.gauge_mode = gauge_mode;
            let options = self.options;
            if let Some(playback) = &mut self.playback {
                playback.rebuild(options).map_err(js_error)?;
            }
            self.sfx_gate = self.playback.as_ref().and_then(SfxGate::from_playback);
            self.sfx_schedule = None;
            self.render();
        }
        Ok(self.loaded_json())
    }

    /// Whether the last render needs another submission attempt.
    pub fn needs_render(&self) -> bool {
        self.render_dirty
    }

    /// Accept a canvas sample only inside the same letterbox used for drawing.
    pub fn pointer(&mut self, id: u32, kind: &str, px: f32, py: f32, time_s: f64) -> bool {
        if self.options.mode != Mode::Game
            || !time_s.is_finite()
            || !self
                .playback
                .as_ref()
                .is_some_and(|p| p.accepts_input_at(time_s))
        {
            return false;
        }
        let (width, height) = self.renderer.surface_size();
        let Some((x, y)) = playfield_to_logical(px, py, width, height) else {
            return false;
        };
        let action = match kind {
            "down" => PointerAction::Down,
            "move" => PointerAction::Move,
            "up" => PointerAction::Up,
            _ => return false,
        };
        self.input.push(PointerEvent {
            pointer: id,
            action,
            x,
            y,
            time_s,
        });
        true
    }

    pub fn clear_input(&mut self) {
        self.input.reset();
    }

    /// Set the authoritative play time and draw. The caller may pass the same time while paused.
    pub fn advance(&mut self, time_s: f64) {
        self.step(time_s);
        self.draw_pending();
    }

    pub fn step(&mut self, time_s: f64) -> u32 {
        if let Some(playback) = &mut self.playback {
            let previous = playback.time_s();
            playback.advance_to_with_input(time_s, Some(&mut self.input));
            // The scene interpolates object positions inside a logic step, so any
            // clock movement is visible on a display faster than 60 Hz. Rendering
            // only at step crossings would freeze the interpolation two frames
            // out of three at 165 Hz.
            self.render_dirty |= playback.time_s() != previous;
            return playback.judgement_events().len() as u32;
        }
        0
    }

    pub fn draw_pending(&mut self) {
        if self.render_dirty {
            self.render();
        }
    }

    /// Set the transport multiplier used for the visual scene and opponent guide line.
    pub fn set_speed(&mut self, speed: f32) {
        if let Some(playback) = &mut self.playback {
            playback.set_speed(speed);
        }
        self.render();
    }

    pub fn restart(&mut self) -> f64 {
        self.input.reset();
        if let Some(playback) = &mut self.playback {
            playback.restart();
        }
        self.render();
        self.playback.as_ref().map(|p| p.time_s()).unwrap_or(0.0)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.render();
    }

    /// Judgement-ring x positions for the loaded difficulty; see `Renderer::set_ring_xs`.
    /// The page passes the difficulty key's split (b/m → two outer slots, h/w → three).
    pub fn set_ring_xs(&mut self, xs: Vec<f32>) {
        self.renderer.set_ring_xs(xs);
        self.render();
    }

    /// Install an optional imported skin atlas. `pixels` is RGBA8 top-to-bottom; the
    /// manifest and pixels are supplied by the player at runtime, outside the repo.
    pub fn set_skin(
        &mut self,
        manifest_json: &str,
        pixels: &[u8],
        width: u32,
        height: u32,
    ) -> Result<String, JsValue> {
        let report = self
            .renderer
            .set_skin(manifest_json, pixels, width, height)
            .map_err(js_error)?;
        self.render();
        Ok(report)
    }

    pub fn set_skin_enabled(&mut self, enabled: bool) {
        self.renderer.set_skin_enabled(enabled);
        self.render();
    }

    /// Object size factor from the customize slider (音符大小): 1.0 is the arcade default.
    /// Rendering-only, the judgement model never sees it.
    pub fn set_object_scale(&mut self, scale: f32) {
        self.renderer.set_object_scale(scale);
        self.render();
    }

    pub fn set_hit_styles(&mut self, alternate_lower: bool, alternate_upper: bool) {
        self.renderer
            .set_hit_styles(alternate_lower, alternate_upper);
        self.render();
    }

    pub fn set_background_style(&mut self, style: u32) {
        self.renderer.set_background_style(style);
        self.render();
    }

    pub fn set_frame_style(&mut self, style: u32) {
        self.renderer.set_frame_style(style);
        self.render();
    }

    /// Judgement-area overlay (corner brackets on the judgement zones); default off.
    pub fn set_judge_area_overlay(&mut self, enabled: bool) {
        self.renderer.set_judge_area_overlay(enabled);
        self.render();
    }

    /// Simultaneous-hit ring style (同時押しエフェクト): false is the flat gold ring
    /// (スタンダード), true the radiating flare ring (クラシック).
    pub fn set_multi_fx_classic(&mut self, classic: bool) {
        self.renderer.set_multi_fx_classic(classic);
        self.render();
    }

    /// Run the whole chart once and return its judgement hash. Game mode only; the native
    /// `rbviewer-hash` helper prints the same value for the same chart and options.
    pub fn run_to_end(&mut self) -> Result<String, JsValue> {
        let playback = self
            .playback
            .as_mut()
            .ok_or_else(|| js_error("no chart loaded"))?;
        let hash = playback
            .run_to_end()
            .ok_or_else(|| js_error("judgement hash is only available in game mode"))?;
        let events = playback.game_state().map(|s| s.events).unwrap_or(0);
        let frame = playback.frame();
        let time = playback.time_s();
        self.render();
        Ok(json!({
            "hash": format!("0x{hash:016x}"),
            "frame": frame,
            "events": events,
            "time": time,
        })
        .to_string())
    }

    /// Onset counts for the transport timeline, computed from the same runtime table the renderer
    /// and judgement use. `bins` is clamped to 1..=4096.
    pub fn timeline_json(&self, bins: u32) -> String {
        let bins = bins.clamp(1, 4096) as usize;
        match &self.playback {
            Some(playback) => json!({
                "bins": bins,
                "first_time": playback.first_time(),
                "end_time": playback.end_time(),
                "counts": playback.note_density(bins),
            })
            .to_string(),
            None => json!({
                "bins": bins,
                "first_time": 0.0,
                "end_time": 0.0,
                "counts": [],
            })
            .to_string(),
        }
    }

    /// Judgement events from `since` (an index into the append-only log) as compact rows:
    /// `[frame, player, note_index, kind, grade, x, y, sfx]`. `sfx` is 0 when the chart-aware
    /// sound policy makes a manual-play rival one-shot yield to a local object. The front end
    /// polls this each frame and resets `since` after a seek/rebuild.
    pub fn events_json(&self, since: u32) -> String {
        let Some(playback) = &self.playback else {
            return json!({"total": 0, "events": []}).to_string();
        };
        let events = playback.judgement_events();
        let start = (since as usize).min(events.len());
        let rows: Vec<Value> = events[start..]
            .iter()
            .map(|event| {
                let sfx = self
                    .sfx_gate
                    .as_ref()
                    .is_none_or(|gate| gate.audible(playback, event));
                json!([
                    event.frame,
                    event.player,
                    event.note_index,
                    event.kind.as_str(),
                    event.grade.index(),
                    event.x,
                    event.y,
                    u8::from(sfx),
                ])
            })
            .collect();
        json!({"total": events.len(), "events": rows}).to_string()
    }

    /// Judgement events from `since` as a `Float64Array` in the packed layout documented by
    /// `PACKED_EVENTS_HEADER`/`PACKED_EVENT_STRIDE`. The numeric kind codes are stable:
    /// 0 hit, 1 head-miss, 2 tick-keep, 3 tick-miss, 4 tail-keep, 5 tail-miss, 6 point-keep,
    /// 7 point-miss, 8 auto-miss. The final row value is the one-shot sound flag (0/1).
    pub fn events_packed(&self, since: u32) -> Vec<f64> {
        let Some(playback) = &self.playback else {
            return vec![0.0, 0.0];
        };
        let events = playback.judgement_events();
        let start = (since as usize).min(events.len());
        let count = events.len() - start;
        let mut packed = Vec::with_capacity(PACKED_EVENTS_HEADER + count * PACKED_EVENT_STRIDE);
        packed.push(events.len() as f64);
        packed.push(count as f64);
        for event in &events[start..] {
            let sfx = self
                .sfx_gate
                .as_ref()
                .is_none_or(|gate| gate.audible(playback, event));
            packed.push(f64::from(event.frame));
            packed.push(f64::from(event.player));
            packed.push(event.note_index as f64);
            packed.push(f64::from(packed_event_kind(event.kind.as_str())));
            packed.push(event.grade.index() as f64);
            packed.push(f64::from(event.x));
            packed.push(f64::from(event.y));
            packed.push(f64::from(u8::from(sfx)));
        }
        packed
    }

    /// Automatic one-shots (rival in manual play, both halves in AutoPlay) as a schedule the
    /// browser can submit to WebAudio ahead of the render loop. The schedule is generated by a
    /// detached deterministic AutoPlay run and cached until the playback configuration changes.
    pub fn sfx_schedule_packed(&mut self) -> Vec<f64> {
        if let Some(schedule) = &self.sfx_schedule {
            return schedule.clone();
        }
        let schedule = self
            .playback
            .as_ref()
            .map(automatic_sfx_schedule)
            .unwrap_or_default();
        let mut packed = Vec::with_capacity(1 + schedule.len() * PACKED_SFX_STRIDE);
        packed.push(schedule.len() as f64);
        for event in schedule {
            packed.push(f64::from(event.frame));
            packed.push(f64::from(event.player));
            packed.push(f64::from(event.key));
            packed.push(f64::from(u8::from(event.hit)));
        }
        self.sfx_schedule = Some(packed.clone());
        packed
    }

    /// Small snapshot for the HUD (called about ten times per second).
    pub fn state_json(&self) -> String {
        self.state_value().to_string()
    }

    /// Lightweight HUD snapshot: only the values the status readout uses, without the full
    /// option set or `game_state` arrays.
    pub fn hud_json(&self) -> String {
        let loaded = self.playback.is_some();
        let mode = self.options.mode.as_str();
        let Some(playback) = &self.playback else {
            return json!({ "loaded": false, "options": { "mode": mode } }).to_string();
        };
        let local = self
            .last_scene
            .as_ref()
            .map(|s| s.notes.iter().filter(|n| n.local).count())
            .unwrap_or(0);
        let total = self.last_scene.as_ref().map(|s| s.notes.len()).unwrap_or(0);
        let bpm = self
            .last_scene
            .as_ref()
            .map(|s| s.bpm)
            .unwrap_or_else(|| playback.runtime().field_bpm_at(playback.frame()));
        let hash = match playback.hash() {
            Some(hash) => json!(format!("0x{hash:016x}")),
            None => Value::Null,
        };
        let game = playback
            .game_state()
            .map(|state| json!({ "events": state.events }));
        json!({
            "loaded": loaded,
            "frame": playback.frame(),
            "bpm": bpm,
            "hash": hash,
            "visible": { "local": local, "opponent": total - local },
            "game": game,
            "options": { "mode": mode },
        })
        .to_string()
    }

    /// Compare the current chart with an arcade capture supplied as a JSON array of
    /// `[frame, note, x, y, c0m, counter, judged]` rows. Runs the same model/frame checks as the native
    /// `arcade` test; used by the browser verification.
    pub fn validate_capture(
        &mut self,
        observations_json: &str,
        frame_offset: i32,
    ) -> Result<String, JsValue> {
        let playback = self
            .playback
            .as_mut()
            .ok_or_else(|| js_error("no chart loaded"))?;
        let observations = parse_capture_rows(observations_json, CaptureCoordinates::Pixel)?;
        let report = playback.compare_capture(&observations, frame_offset);
        self.render();
        serde_json::to_string(&report).map_err(|e| js_error(e.to_string()))
    }

    /// Compare the current chart with an arcade capture supplied as a JSON array of
    /// `[frame, note, ax, ay, c0m, counter, judged]` rows, using the game's float position and the
    /// route-level lag window. This is the run1a check (an uncapped capture, where frame numbers are
    /// not comparable); the native `arcade_run1` test runs the same method.
    pub fn validate_route_capture(&mut self, observations_json: &str) -> Result<String, JsValue> {
        let playback = self
            .playback
            .as_mut()
            .ok_or_else(|| js_error("no chart loaded"))?;
        let observations = parse_capture_rows(observations_json, CaptureCoordinates::Float)?;
        let report = playback.compare_route_float(&observations);
        self.render();
        serde_json::to_string(&report).map_err(|e| js_error(e.to_string()))
    }

    /// Full state plus the visible scene; used by the browser smoke test and for debugging.
    pub fn debug_json(&self) -> String {
        let mut value = self.state_value();
        value["scene"] = match &self.last_scene {
            Some(scene) => json!(scene),
            None => Value::Null,
        };
        value["first_frame"] = json!(self.playback.as_ref().map(|p| p.first_frame()));
        value["end_frame"] = json!(self.playback.as_ref().map(|p| p.end_frame()));
        value.to_string()
    }

    /// Loaded chart summary, bounds and options.
    pub fn loaded_json(&self) -> String {
        let mut value = self.base_snapshot();
        if let Some(playback) = &self.playback {
            value["name"] = json!(self.chart_name);
            add_playback_fields(&mut value, playback);
            value["info"] = json!(playback.info());
        }
        value.to_string()
    }
}

impl Viewer {
    fn base_snapshot(&self) -> Value {
        json!({
            "loaded": self.playback.is_some(),
            "backend": self.renderer.backend(),
            "options": self.options.snapshot(),
        })
    }

    fn state_value(&self) -> Value {
        let mut value = self.base_snapshot();
        value["name"] = json!(self.chart_name);
        let Some(playback) = &self.playback else {
            return value;
        };
        add_playback_fields(&mut value, playback);
        let local = self
            .last_scene
            .as_ref()
            .map(|s| s.notes.iter().filter(|n| n.local).count())
            .unwrap_or(0);
        let total = self.last_scene.as_ref().map(|s| s.notes.len()).unwrap_or(0);
        value["bpm"] = json!(self
            .last_scene
            .as_ref()
            .map(|s| s.bpm)
            .unwrap_or_else(|| playback.runtime().field_bpm_at(playback.frame())));
        value["hash"] = match playback.hash() {
            Some(hash) => json!(format!("0x{hash:016x}")),
            None => Value::Null,
        };
        value["visible"] = json!({ "local": local, "opponent": total - local });
        value["game"] = match playback.game_state() {
            Some(state) => json!(state),
            None => Value::Null,
        };
        value
    }

    fn sync_ready_duration(&mut self) {
        if let Some(playback) = &mut self.playback {
            playback.set_ready_frames(self.renderer.ready_frames());
        }
    }

    fn render(&mut self) {
        let previous = self.last_scene.take();
        self.last_scene = self
            .playback
            .as_mut()
            .map(|playback| playback.scene_with_caption_rows_reusing_spares(false, previous));
        // Preview mode always shows both halves, so both judgement lines are visible even though
        // the "show opponent" product option is off.
        let show_opponent = self.options.shows_opponent();
        self.render_dirty = !self
            .renderer
            .render(self.last_scene.as_ref(), show_opponent);
    }
}

fn add_playback_fields(value: &mut Value, playback: &Playback) {
    value["first_time"] = json!(playback.first_time());
    value["end_time"] = json!(playback.end_time());
    value["duration"] = json!(playback.duration_s());
    value["time"] = json!(playback.time_s());
    value["frame"] = json!(playback.frame());
}
