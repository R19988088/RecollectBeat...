//! One play session: a loaded song, the playback cursor driven by the clock model, pointer
//! input and the audio sink. Owned by the render thread; the JNI bridge only sends commands.
//!
//! Chart time runs from the silent lead-in to the chart end. Every touch is converted to chart
//! time through the same clock model the cursor uses, so a touch is judged in the logic step in
//! which it physically happened, not the one in which the render thread happened to read it.

use rbsim::Grade;
use rbtime::{Anchor, ClockModel, MonotonicNs};
use rbviewer_core::layout::{playfield_to_logical_fit, Fit};
use rbviewer_core::playback::{BUILTIN_READY_FRAMES, CHART_PREROLL_FRAMES, STAGE_ENTRY_FRAMES};
use rbviewer_core::{
    time_at_frame, Mode, Options, Playback, PointerAction, PointerEvent, PointerTracker, Scene,
    DEFAULT_SEED,
};

use crate::input::{RawTouch, TouchAction};
use crate::song::LoadedSong;

/// Frames of the failed-play shutter (`gmparts/shutter`) before the result screen.
/// sets the fail flag and the 120-frame shutter keeps its last pose.
pub const FAILED_SHUTTER_FRAMES: i32 = 118;

/// Default lead for a chart starting at or after the ordinary preroll. Imported
/// READY clips and earlier chart onsets can give a session a different lead.
pub const LEAD_S: f64 = (STAGE_ENTRY_FRAMES + BUILTIN_READY_FRAMES + CHART_PREROLL_FRAMES) as f64
    / rbviewer_core::LOGIC_HZ;

/// Arcade gauge ceiling (`rbsim::score` clamps to this value).
pub const GAUGE_MAX: i32 = 500;

/// What the session needs from an audio output. Implementations: [`SilentSink`] and, once the
/// audio crate is wired in, the real mixer/output pair.
pub trait AudioSink {
    /// Queue a judgement sound effect at the given linear gain; returns whether the output's
    /// bank holds `key`. Silent sinks have no bank and return false.
    fn trigger_sfx(&self, key: &str, gain: f32) -> bool {
        let _ = (key, gain);
        false
    }
    /// Queue a one-shot at a stream frame. Real sinks use the mixer timeline; simple sinks
    /// retain the immediate behavior so portable tests can observe the trigger.
    fn schedule_sfx(&self, key: &str, gain: f32, stream_frame: u64) -> bool {
        let _ = stream_frame;
        self.trigger_sfx(key, gain)
    }
    /// Start a keyed looping effect (long-note keeps); re-keying an active loop is a no-op.
    fn loop_sfx(&self, loop_id: &str, key: &str, gain: f32) {
        let _ = (loop_id, key, gain);
    }
    fn schedule_loop_sfx(&self, loop_id: &str, key: &str, gain: f32, stream_frame: u64) {
        let _ = stream_frame;
        self.loop_sfx(loop_id, key, gain);
    }
    /// Release one keyed loop (plays out the current iteration); unknown ids are ignored.
    fn release_sfx_loop(&self, loop_id: &str) {
        let _ = loop_id;
    }
    fn release_sfx_loop_at(&self, loop_id: &str, stream_frame: u64) {
        let _ = stream_frame;
        self.release_sfx_loop(loop_id);
    }
    /// Drop every keyed loop at once (session end/restart).
    fn release_all_sfx_loops(&self) {}
    fn sample_rate(&self) -> u32;
    /// Install the song at frame 0 without advancing output.
    fn prepare(&mut self);
    /// Start advancing from frame 0 after all pre-scheduled effects are queued; returns the
    /// first clock anchor.
    fn start(&mut self, now_ns: MonotonicNs) -> Anchor;
    /// The newest anchor since the last call, if the output reported one.
    fn latest_anchor(&self) -> Option<Anchor>;
    fn pause(&mut self);
    /// Resume from the paused position; `chart_frames` is the stream frame the song resumes at.
    fn resume(&mut self, now_ns: MonotonicNs, chart_frames: u64) -> Anchor;
    fn stop(&mut self);
}

/// No audio device or no audio file: the monotonic clock is the authority and the chart runs at
/// the nominal rate from an anchor placed at the play instant.
pub struct SilentSink {
    rate: u32,
}

impl SilentSink {
    pub fn new(rate: u32) -> SilentSink {
        SilentSink { rate }
    }
}

impl AudioSink for SilentSink {
    fn sample_rate(&self) -> u32 {
        self.rate
    }

    fn prepare(&mut self) {}

    fn start(&mut self, now_ns: MonotonicNs) -> Anchor {
        Anchor {
            monotonic_ns: now_ns,
            audio_frames: 0,
        }
    }

    fn latest_anchor(&self) -> Option<Anchor> {
        None
    }

    fn pause(&mut self) {}

    fn resume(&mut self, now_ns: MonotonicNs, chart_frames: u64) -> Anchor {
        Anchor {
            monotonic_ns: now_ns,
            audio_frames: chart_frames,
        }
    }

    fn stop(&mut self) {}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Ready,
    Playing,
    Paused,
    Ended,
}

/// Gain of the rival half's hit sound relative to the local one. The viewer mixes the
/// opponent at 0.45 against 0.75 ; the cabinet's own balance is not measured.
const RIVAL_GAIN: f32 = 0.6;

/// Hit/correct judgement sound configuration, shared with the JNI layer.
///
/// `hit_gain <= 0` mutes the percussive tap sound (hit_just/great/good by grade);
/// `correct_gain <= 0` mutes the 正解音 accent layered on JUST hits. Keys map to decoded PCM
/// installed through `nativeInstallHitSfx`; a missing or undecodable file simply never sounds.
#[derive(Debug, Clone, Copy)]
pub struct SfxConfig {
    pub hit_gain: f32,
    pub correct_gain: f32,
}

impl Default for SfxConfig {
    fn default() -> Self {
        // Off until Kotlin installs files and the user enables them in settings.
        SfxConfig {
            hit_gain: 0.0,
            correct_gain: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct FinishedResult {
    collection: Option<super::collection::CollectionResult>,
    opponent_rate: rbsim::score::ResultRate,
    rate: rbsim::score::ResultRate,
    normal_clear: bool,
    started_ns: MonotonicNs,
    entrance_skipped: bool,
}

#[derive(Clone, Copy)]
enum ScheduledLayer {
    Hit { rival: bool },
    Correct,
}

#[derive(Clone)]
enum ScheduledAction {
    OneShot {
        key: &'static str,
        fallback: Option<&'static str>,
        layer: ScheduledLayer,
    },
    LoopStart {
        key: &'static str,
        layer: ScheduledLayer,
    },
    LoopEnd,
}

#[derive(Clone)]
struct ScheduledSfx {
    frame: i32,
    note_index: usize,
    action: ScheduledAction,
}

const LOCAL_SFX_JUST: u16 = 1 << 0;
const LOCAL_SFX_GREAT: u16 = 1 << 1;
const LOCAL_SFX_GOOD: u16 = 1 << 2;
const LOCAL_SFX_LONG_ON: u16 = 1 << 3;
const LOCAL_SFX_LONG_END: u16 = 1 << 4;

// waits for the 40-step transition, then waits 60 more steps.
pub(crate) const RESULT_ENTRANCE_LEAD: i32 = 40 + 60;

pub struct Session {
    playback: Playback,
    collection: Option<super::collection::SavedCollection>,
    tracker: PointerTracker,
    clock: ClockModel,
    lead_s: f64,
    audio: Box<dyn AudioSink>,
    phase: Phase,
    result: Option<FinishedResult>,
    surface: (u32, u32),
    /// Chart time from the clock model, including the lead-in that lies before the playable
    /// span (`Playback::advance_to` clamps its own cursor, so it cannot report this).
    chart_t: Option<f64>,
    render_scene: Option<Scene>,
    telemetry: TouchTelemetry,
    sfx_telemetry: SfxTelemetry,
    sfx: SfxConfig,
    scheduled_sfx: Vec<ScheduledSfx>,
    /// Local chart attacks for the manual-mode rival yield gate; `None` in AutoPlay.
    local_sound_frames: Option<LocalSoundFrames>,
    /// Frame of the newest dynamic rival reflection one-shot (one attack per frame).
    reflection_sfx_frame: std::cell::Cell<i32>,
    /// Number of judgement events already scanned for sound triggers.
    sfx_cursor: usize,
    /// One-shot dedupe for the current local judgement frame. Simultaneous chord objects and
    /// a head with a same-frame switch point sound once per voice, matching the viewer.
    local_sfx_frame: std::cell::Cell<i32>,
    local_sfx_mask: std::cell::Cell<u16>,
    /// The next real DAC anchor after a start/resume rebases instead of smoothing away the
    /// difference from the nominal write-head estimate.
    rebase_clock_on_anchor: bool,
    /// Effective judgement area scale of this load, echoed in the HUD snapshot so the result
    /// screen can mark a run played at a non-arcade area.
    judge_area_percent: u16,
    /// Active hold keeps keyed by note index: (frame the keep started, frame the body ends).
    /// Drives keep loop sounds and the persistent switch caption. Ordinary hold captions
    /// follow contact in the simulation, including release grace and late re-grabs.
    active_holds: std::collections::HashMap<usize, (i32, i32)>,
    /// Chart identity kept for the debug dump (the playback owns the chart itself).
    title: String,
    artist: String,
    difficulty: String,
    /// Number of chart objects the local player judges. Fixed for the loaded chart.
    local_objects: usize,
}

/// Running statistics of touch-to-step latency, logged periodically.
#[derive(Debug, Default)]
struct TouchTelemetry {
    events: u64,
    lag_sum: u64,
    lag_max: i32,
}

impl TouchTelemetry {
    fn record(&mut self, lag: i32) {
        self.events += 1;
        self.lag_sum += u64::try_from(lag.max(0)).unwrap_or(0);
        self.lag_max = self.lag_max.max(lag);
        let first = self.events == 1;
        if first || self.events.is_multiple_of(64) {
            let window = if first { 1 } else { 64 };
            let avg = self.lag_sum as f64 / f64::from(window);
            log::info!(
                target: "rbtelemetry",
                "touch lag over last {window} events: avg {avg:.1} steps, max {} step(s)",
                self.lag_max
            );
            self.lag_sum = 0;
            self.lag_max = 0;
        }
    }
}

/// Counts of judgement sounds, logged every 64 local hits. On the device this tells a silent
/// stretch apart: hits that produced no trigger mean the bank lacks the voice (or sound is
/// off), while a run without hits means nothing was judged in the first place.
#[derive(Debug, Default)]
struct SfxTelemetry {
    local_hits: u64,
    local_sounded: u64,
    rival_hits: u64,
    rival_sounded: u64,
}

impl SfxTelemetry {
    fn record(&mut self, rival: bool, sounded: bool) {
        if rival {
            self.rival_hits += 1;
            self.rival_sounded += u64::from(sounded);
        } else {
            self.local_hits += 1;
            self.local_sounded += u64::from(sounded);
        }
        if self.local_hits == 64 {
            log::info!(
                target: "rbtelemetry",
                "sfx over the last 64 local hits: local {}/64 sounded, rival {}/{} sounded",
                self.local_sounded,
                self.rival_sounded,
                self.rival_hits
            );
            *self = Self::default();
        }
    }
}

/// Nearest judgement-ring x of the arcade layout. The rings sit at x = 128/384/640 on both
/// halves (mirrored), so the candidates are the same set on either side of the centre line.
fn snap_to_judge_ring(x: i32) -> i32 {
    [128i32, 384, 640]
        .iter()
        .min_by_key(|ring| (**ring - x).abs())
        .copied()
        .unwrap_or(x)
}

fn autoplay_hit_key(grade: Grade) -> Option<&'static str> {
    match grade {
        Grade::Just => Some("hit_just"),
        Grade::Great => Some("hit_great"),
        Grade::Good => Some("hit_good"),
        _ => None,
    }
}

fn local_hit_bit(grade: Grade) -> Option<u16> {
    match grade {
        Grade::Just => Some(LOCAL_SFX_JUST),
        Grade::Great => Some(LOCAL_SFX_GREAT),
        Grade::Good => Some(LOCAL_SFX_GOOD),
        _ => None,
    }
}

/// Audio-path skew between the local SoundPool one-shot and the mixer rival voice.
///
/// On the Android output path the local one-shot is queued through SoundPool while rival voices
/// are mixed on the audio callback; the measured skew is ~74 ms (about 4.4 logic frames at
/// 60 Hz). Round up to five frames so a local hit that lands after its chart arrival still
/// overlaps the rival voice in the player's ear.
const RIVAL_PAIR_AUDIO_PAD_STEPS: i32 = 5;

/// Largest reach accepted for one local attack, in logic frames (one second). A degenerate route
/// direction must not turn the flam guard into a chart-wide mute.
const RIVAL_PAIR_MAX_REACH_STEPS: i32 = 60;

/// Frames before and after a local note's nominal arrival during which a touch can judge it.
///
/// A tap's GOOD judgement has no timing window of its own. Bottom objects can be touched as soon
/// as they enter their judge rectangle (`MIN_BOTTOM_HIT_Y`, 122 px before the 1P line and
/// mirrored on the upper half) and stay hittable until they cross the pass line (`pass_line`,
/// 106 px past the line). TOP objects instead use `judge_rect`'s direct `|tap_y - y| <=
/// half_height` test, scaled by the same judge area. Both spans are converted to frames with
/// the note's actual route speed: the folded template length from `note_route_points` over the
/// note's actual flight steps (a chart source waits `source_entry_steps` at the entry before
/// its route table is rebuilt), matching `rbsim::route::segments`. Long heads pin at the
/// target and are missed once `c0 <= LONG_HEAD_MISS_C0`; because the arrival step judges at
/// `c0 == 1`, the last hittable late frame is `-LONG_HEAD_MISS_C0` (10 frames after arrival).
/// Switch points use the fixed `SWITCH_POINT_WINDOW` (`-9..=9`).
fn local_touch_reach(
    note: &rbsim::RuntimeNote,
    arrival_bpm: f64,
    judge_area: rbsim::JudgeArea,
) -> (i32, i32) {
    use rbsim::geometry::{LINE_1P, LINE_2P};
    use rbsim::judge::{judge_rect, LONG_HEAD_MISS_C0, MIN_BOTTOM_HIT_Y};

    let (early_px, late_px) = if note.top {
        let reach = judge_rect(note.kind, true, note.t190, note.isset, 0, 0, 0, judge_area)
            .map_or(0, |rect| rect.y1);
        (reach, reach)
    } else {
        let line = note.geo.judge_line(note.route_side);
        let gate = if note.route_side == 1 {
            MIN_BOTTOM_HIT_Y
        } else {
            LINE_1P + LINE_2P - MIN_BOTTOM_HIT_Y
        };
        let pass = note.geo.pass_line(note.route_side);
        ((line - gate).abs(), (pass - line).abs())
    };

    let (points, cmds) = rbsim::actor::note_route_points(note);
    let mut total = 0.0_f64;
    let mut prev = points[0];
    let mut dir_y = 0.0_f64;
    for &cmd in cmds.iter() {
        if matches!(cmd, 0 | 4 | 5 | 6) {
            continue;
        }
        let Some(next) = points.get(usize::from(cmd)).copied().flatten() else {
            continue;
        };
        let Some(a) = prev else {
            continue;
        };
        let (dx, dy) = (f64::from(next.0 - a.0), f64::from(next.1 - a.1));
        let len = (dx * dx + dy * dy).sqrt();
        total += len;
        if len > 0.0 {
            dir_y = dy / len;
        }
        prev = Some(next);
    }
    if let (Some(a), Some(b)) = (prev, points[4]) {
        let (dx, dy) = (f64::from(b.0 - a.0), f64::from(b.1 - a.1));
        let len = (dx * dx + dy * dy).sqrt();
        total += len;
        if len > 0.0 {
            dir_y = dy / len;
        }
    }
    let flight_frames = if note.is_source {
        let wait = f64::from(rbsim::runtime::source_entry_steps(
            note.start_frames,
            arrival_bpm,
        ));
        (f64::from(note.fly_frames) - wait).max(1.0)
    } else {
        f64::from(note.fly_frames)
    };
    if total <= 0.0 || note.fly_frames <= 0 {
        return (0, 0);
    }
    let speed = total / flight_frames;
    let vy = (dir_y.abs() * speed).max(f64::EPSILON);
    let frames =
        |px: i32| ((f64::from(px) / vy).ceil() as i32).clamp(0, RIVAL_PAIR_MAX_REACH_STEPS);
    let early = frames(early_px);
    let late = if note.kind.is_long() {
        frames(late_px).min(-LONG_HEAD_MISS_C0)
    } else {
        frames(late_px)
    };
    (early, late)
}

/// Frame spans in which a local attack can sound and still interleave with the rival voice.
///
/// The chart loader resolves random-lane objects independently for each side, so a local and a
/// rival object authored at the same arrival can end in different slots. The sound policy only
/// needs "can a local attack sound here", not which lane it occupies.
#[derive(Default)]
struct LocalSoundFrames {
    windows: Vec<(i32, i32)>,
}

impl LocalSoundFrames {
    fn collect(source: &Playback) -> Self {
        use rbsim::judge::SWITCH_POINT_WINDOW;

        let judge_area = source.options().judge_area();
        let mut windows = Vec::new();
        for note in source.runtime().notes() {
            if !note.is_local() {
                continue;
            }
            let arrival = note.arrival();
            let bpm = source.runtime().bpm_at(arrival);
            let (early, late) = local_touch_reach(note, bpm, judge_area);
            windows.push((
                arrival.saturating_sub(early + RIVAL_PAIR_AUDIO_PAD_STEPS),
                arrival.saturating_add(late + RIVAL_PAIR_AUDIO_PAD_STEPS),
            ));
            for point in &note.switch_points {
                let frame = arrival.saturating_add(*point);
                windows.push((
                    frame.saturating_add(SWITCH_POINT_WINDOW.min - RIVAL_PAIR_AUDIO_PAD_STEPS),
                    frame.saturating_add(SWITCH_POINT_WINDOW.max + RIVAL_PAIR_AUDIO_PAD_STEPS),
                ));
            }
        }
        Self {
            windows: merge_windows(windows),
        }
    }

    /// True when a rival voice at `frame` can interleave with a local attack. Simultaneous chart
    /// objects sound as one local attack in manual play; lane identity is deliberately ignored
    /// because random lanes are resolved per side.
    fn has_pair(&self, frame: i32) -> bool {
        let index = self.windows.partition_point(|&(_, hi)| hi < frame);
        self.windows.get(index).is_some_and(|&(lo, _)| lo <= frame)
    }
}

fn merge_windows(mut windows: Vec<(i32, i32)>) -> Vec<(i32, i32)> {
    windows.sort_unstable_by_key(|&(lo, _)| lo);
    let mut merged: Vec<(i32, i32)> = Vec::with_capacity(windows.len());
    for (lo, hi) in windows {
        debug_assert!(lo <= hi);
        if let Some(last) = merged.last_mut() {
            if lo <= last.1.saturating_add(1) {
                last.1 = last.1.max(hi);
                continue;
            }
        }
        merged.push((lo, hi));
    }
    merged
}

/// Build deterministic AutoPlay and CPU-opponent sound events ahead of the display clock.
///
/// AutoPlay has no input, and the CPU opponent is independent of local input, so a core replay
/// can convert their judgement frames into output sample positions before the first frame.
///
/// In manual play the rival's reflection targets are deliberately left out of this static
/// schedule: they are spawned by the source object's judgement and are triggered from the live
/// judgement log by [`Session::sound_new_judgements`]. Opponent source objects remain scheduled
/// here. AutoPlay keeps every event because both halves run through the same deterministic core.
fn build_scheduled_sfx(
    source: &Playback,
    local_frames: Option<&LocalSoundFrames>,
) -> Vec<ScheduledSfx> {
    use rbsim::EventKind;

    let mut replay = match Playback::new(source.chart().clone(), source.options()) {
        Ok(replay) => replay,
        Err(error) => {
            log::warn!("cannot precompute autoplay sounds: {error}");
            return Vec::new();
        }
    };
    let mut schedule = Vec::new();
    let note_meta = |index: usize| {
        source
            .runtime()
            .notes()
            .get(index)
            .map(|note| (note.kind.is_long(), note.arrival() + note.body_frames() + 4))
    };
    let mut seen_one_shots = std::collections::HashSet::new();
    let mut push_one_shot = |schedule: &mut Vec<ScheduledSfx>,
                             frame: i32,
                             note_index: usize,
                             key: &'static str,
                             fallback: Option<&'static str>,
                             rival: bool,
                             layer: ScheduledLayer| {
        if !seen_one_shots.insert((frame, key, rival)) {
            return;
        }
        schedule.push(ScheduledSfx {
            frame,
            note_index,
            action: ScheduledAction::OneShot {
                key,
                fallback,
                layer,
            },
        });
    };
    let manual = source.options().mode != Mode::Auto;
    replay.advance_to(time_at_frame(replay.end_frame()));
    for event in replay.judgement_events() {
        let rival = event.player != 0;
        if !rival && manual {
            continue;
        }
        if rival {
            if let Some(frames) = local_frames {
                let note = source.runtime().notes().get(event.note_index);
                // Manual reflections are spawned when their source is judged; schedule them
                // from the live judgement log so misses, late touches and long-note sources
                // all produce the same timeline as the simulation.
                if note.is_some_and(|note| note.source_index().is_some()) {
                    continue;
                }
                let nominal = match (event.kind, note) {
                    // A short-flight object can be scheduled at a clamped actor frame, so pair
                    // the chart's nominal arrival rather than event.frame.
                    (EventKind::Hit, Some(note)) => note.arrival(),
                    _ => event.frame,
                };
                if frames.has_pair(nominal) {
                    continue;
                }
            }
        }
        match event.kind {
            EventKind::Hit | EventKind::PointKeep => {
                // The manual CPU replay grades switch points as KEEP, while AutoPlay grades
                // them JUST; the rival's point voice is the same plain tap in both cases.
                let grade_key = match event.kind {
                    EventKind::PointKeep if rival => Some("hit_just"),
                    _ => autoplay_hit_key(event.grade),
                };
                if let Some(grade_key) = grade_key {
                    let (key, fallback) = if rival {
                        ("rival", Some(grade_key))
                    } else {
                        (grade_key, None)
                    };
                    push_one_shot(
                        &mut schedule,
                        event.frame,
                        event.note_index,
                        key,
                        fallback,
                        rival,
                        ScheduledLayer::Hit { rival },
                    );
                    if !rival && event.grade == Grade::Just {
                        push_one_shot(
                            &mut schedule,
                            event.frame,
                            event.note_index,
                            "hit_correct",
                            None,
                            false,
                            ScheduledLayer::Correct,
                        );
                    }
                    if !rival
                        && event.kind == EventKind::Hit
                        && note_meta(event.note_index).is_some_and(|(long, _)| long)
                    {
                        push_one_shot(
                            &mut schedule,
                            event.frame,
                            event.note_index,
                            "long_on",
                            None,
                            false,
                            ScheduledLayer::Hit { rival: false },
                        );
                        schedule.push(ScheduledSfx {
                            frame: event.frame,
                            note_index: event.note_index,
                            action: ScheduledAction::LoopStart {
                                key: "long_loop",
                                layer: ScheduledLayer::Hit { rival: false },
                            },
                        });
                    }
                }
            }
            EventKind::TailKeep | EventKind::TailMiss
                if !rival && note_meta(event.note_index).is_some_and(|(long, _)| long) =>
            {
                schedule.push(ScheduledSfx {
                    frame: event.frame,
                    note_index: event.note_index,
                    action: ScheduledAction::LoopEnd,
                });
                if event.kind == EventKind::TailKeep {
                    push_one_shot(
                        &mut schedule,
                        event.frame,
                        event.note_index,
                        "long_end",
                        None,
                        false,
                        ScheduledLayer::Hit { rival: false },
                    );
                }
            }
            _ => {}
        }
    }
    schedule
}

impl Session {
    pub fn new(
        loaded: LoadedSong,
        player_side: u8,
        hi_speed: f32,
        audio: Box<dyn AudioSink>,
    ) -> Result<Session, String> {
        Self::with_ready(loaded, player_side, hi_speed, audio, BUILTIN_READY_FRAMES)
    }

    pub fn with_ready(
        loaded: LoadedSong,
        player_side: u8,
        hi_speed: f32,
        audio: Box<dyn AudioSink>,
        ready_frames: i32,
    ) -> Result<Session, String> {
        Self::with_audio(loaded, player_side, hi_speed, ready_frames, |_| audio)
    }

    pub fn with_audio(
        loaded: LoadedSong,
        player_side: u8,
        hi_speed: f32,
        ready_frames: i32,
        make_audio: impl FnOnce(f64) -> Box<dyn AudioSink>,
    ) -> Result<Session, String> {
        Self::with_audio_gauge(
            loaded,
            player_side,
            hi_speed,
            rbsim::GaugeMode::Standard,
            true,
            false,
            rbsim::JUDGE_AREA_DEFAULT_PERCENT,
            ready_frames,
            make_audio,
        )
    }

    /// Same as [`Session::with_audio`] with an explicit gauge rule (`request +0x434`).
    /// The rule is a play option: HARD is selectable on every difficulty.
    /// `show_opponent` is the player's presentation toggle; dual play ignores it and keeps
    /// both halves visible because both are touch-driven. `autoplay` switches the engine to
    /// the all-JUST AutoPlay mode: input is ignored and neither the result nor the Just
    /// Collection record is persisted, since machine play must not write scores.
    #[allow(clippy::too_many_arguments)]
    pub fn with_audio_gauge(
        loaded: LoadedSong,
        player_side: u8,
        hi_speed: f32,
        gauge_mode: rbsim::GaugeMode,
        show_opponent: bool,
        autoplay: bool,
        judge_area_percent: u16,
        ready_frames: i32,
        make_audio: impl FnOnce(f64) -> Box<dyn AudioSink>,
    ) -> Result<Session, String> {
        // Normal play keeps the arcade's two-sided presentation. creates both
        // `jr_gauge_tubu` and `jr_gauge_rival`, and creates the YOU/RIVAL score
        // actors before choosing the 1P or 2P variant. Solo play can hide the upper half
        // with the show-opponent setting; dual play drives both halves from touch, so they
        // are always part of the presentation. AutoPlay is presentation-neutral: the machine
        // still judges both halves, but the solo display toggle gates the drawing exactly
        // like normal play.
        // The arcade dual rule locks HI-SPEED at 1x (docs/tech-profile.md).
        let dual = player_side == 2;
        let options = Options {
            seed: DEFAULT_SEED,
            player_side,
            show_opponent: show_opponent || dual,
            mode: if autoplay { Mode::Auto } else { Mode::Game },
            hi_speed: if dual { 1.0 } else { hi_speed },
            gauge_mode,
            judge_area_percent,
        };
        let mut playback = Playback::new(loaded.chart, options)?;
        playback.set_ready_frames(ready_frames);
        if let Some(difficulty) = crate::song::parse_difficulty(&loaded.summary.difficulty) {
            playback.set_difficulty(difficulty);
        }
        playback.advance_to(playback.first_time());
        let lead_s = -playback.first_time();
        let local_sound_frames =
            (options.mode != Mode::Auto).then(|| LocalSoundFrames::collect(&playback));
        let scheduled_sfx = build_scheduled_sfx(&playback, local_sound_frames.as_ref());
        let local_objects = playback
            .runtime()
            .notes()
            .iter()
            .filter(|note| note.is_local())
            .count();
        let audio = make_audio(lead_s);
        let clock = ClockModel::new(audio.sample_rate(), lead_s);
        Ok(Session {
            playback,
            collection: None,
            tracker: PointerTracker::new(),
            clock,
            lead_s,
            audio,
            phase: Phase::Ready,
            result: None,
            surface: (1, 1),
            chart_t: None,
            render_scene: None,
            telemetry: TouchTelemetry::default(),
            sfx_telemetry: SfxTelemetry::default(),
            sfx: SfxConfig::default(),
            scheduled_sfx,
            local_sound_frames,
            reflection_sfx_frame: std::cell::Cell::new(i32::MIN),
            sfx_cursor: 0,
            local_sfx_frame: std::cell::Cell::new(i32::MIN),
            local_sfx_mask: std::cell::Cell::new(0),
            rebase_clock_on_anchor: false,
            judge_area_percent,
            active_holds: std::collections::HashMap::new(),
            title: loaded.summary.title,
            artist: loaded.summary.artist,
            difficulty: loaded.summary.difficulty,
            local_objects,
        })
    }

    pub fn load_collection(
        &mut self,
        path: std::path::PathBuf,
        other: Option<&std::path::Path>,
        enabled: bool,
    ) {
        match super::collection::SavedCollection::load(path, other, enabled, &self.playback) {
            Ok(saved) => {
                self.playback.set_collection_record(&saved.record, enabled);
                self.collection = Some(saved);
            }
            Err(error) => log::warn!("cannot load Just Collection record: {error}"),
        }
    }

    pub fn set_surface(&mut self, width: u32, height: u32) {
        self.surface = (width.max(1), height.max(1));
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn player_side(&self) -> u8 {
        self.playback.options().player_side
    }

    pub fn difficulty(&self) -> &str {
        &self.difficulty
    }

    /// Whether the opponent half is part of the presentation (dual play drives both halves).
    pub fn shows_opponent(&self) -> bool {
        self.playback.options().shows_opponent()
    }

    /// Transport time in seconds, including the silent lead-in and any imported READY clip.
    pub fn chart_time(&self) -> f64 {
        self.chart_t.unwrap_or(-self.lead_s)
    }

    pub fn first_time(&self) -> f64 {
        self.playback.first_time()
    }

    /// Touches queued but not yet applied to a step.
    pub fn pending_touches(&self) -> usize {
        self.tracker.pending_len()
    }

    /// Index of the first object on the local player's side.
    pub fn first_local_note(&self) -> Option<usize> {
        self.playback
            .runtime()
            .notes()
            .iter()
            .position(|note| note.is_local())
    }

    /// Where object `index` reaches its judge line, in logical pixels.
    pub fn target_point(&self, index: usize) -> (i32, i32) {
        self.playback.runtime().note(index).target_point()
    }

    /// Chart time at which object `index` arrives.
    pub fn arrival_time_s(&self, index: usize) -> f64 {
        rbviewer_core::time_at_frame(self.playback.runtime().note(index).arrival())
    }

    /// Start from the beginning (also from `Ended`), or resume from `Paused`.
    pub fn play(&mut self, now_ns: MonotonicNs) {
        match self.phase {
            Phase::Paused => self.resume(now_ns),
            Phase::Ready => {
                self.audio.prepare();
                self.schedule_autoplay_sfx();
                let anchor = self.audio.start(now_ns);
                self.clock.anchor(anchor);
                self.rebase_clock_on_anchor = true;
                self.phase = Phase::Playing;
            }
            Phase::Ended => {
                self.result = None;
                self.playback.restart();
                self.tracker.reset();
                self.clock.reset();
                self.chart_t = None;
                self.sfx_cursor = 0;
                self.reflection_sfx_frame.set(i32::MIN);
                self.local_sfx_frame.set(i32::MIN);
                self.local_sfx_mask.set(0);
                self.active_holds.clear();
                self.audio.release_all_sfx_loops();
                self.audio.prepare();
                self.schedule_autoplay_sfx();
                let anchor = self.audio.start(now_ns);
                self.clock.anchor(anchor);
                self.rebase_clock_on_anchor = true;
                self.phase = Phase::Playing;
            }
            Phase::Playing => {}
        }
    }

    pub fn pause(&mut self) {
        if self.phase == Phase::Playing {
            self.audio.pause();
            // The mixer writes silence and freezes its output position while paused, so
            // active and scheduled keyed loops resume on the same frame after resume.
            self.phase = Phase::Paused;
        }
    }

    pub fn resume(&mut self, now_ns: MonotonicNs) {
        if self.phase != Phase::Paused {
            return;
        }
        let chart_frames = ((self.chart_time() + self.lead_s) * f64::from(self.audio.sample_rate()))
            .round()
            .max(0.0) as u64;
        let anchor = self.audio.resume(now_ns, chart_frames);
        // The song resumes at a different position than the monotonic clock predicts, so the
        // model is rebuilt from this anchor instead of smoothing it in.
        self.clock.reset();
        self.clock.anchor(anchor);
        self.rebase_clock_on_anchor = true;
        self.phase = Phase::Playing;
    }

    /// Back to `Ready` at the first frame; the next `play` starts over.
    pub fn stop(&mut self) {
        self.audio.stop();
        self.audio.release_all_sfx_loops();
        self.playback.restart();
        self.tracker.reset();
        self.clock.reset();
        self.rebase_clock_on_anchor = false;
        self.sfx_cursor = 0;
        self.reflection_sfx_frame.set(i32::MIN);
        self.local_sfx_frame.set(i32::MIN);
        self.local_sfx_mask.set(0);
        self.active_holds.clear();
        self.chart_t = None;
        self.phase = Phase::Ready;
        self.result = None;
    }

    /// Queue a decoded touch. Presses outside the playfield are ignored; releases are always
    /// forwarded (clamped) so a pointer that leaves the field cannot stay held.
    pub fn push_touch(&mut self, raw: RawTouch) {
        if self.phase != Phase::Playing {
            return;
        }
        let (width, height) = self.surface;
        // Must match the renderer's fit — the shell sets WidthFirst on phones.
        let logical = playfield_to_logical_fit(raw.x, raw.y, width, height, Fit::WidthFirst);
        let (x, y) = match logical {
            Some(point) => point,
            None if raw.action == TouchAction::Up => (
                raw.x.clamp(0.0, 767.0) as i32,
                raw.y.clamp(0.0, 1359.0) as i32,
            ),
            None => return,
        };
        let Some(time_s) = self
            .clock
            .chart_time(raw.event_time_ns.max(0) as MonotonicNs)
        else {
            return;
        };
        if !self.playback.accepts_input_at(time_s) {
            return;
        }
        let action = match raw.action {
            TouchAction::Down => PointerAction::Down,
            TouchAction::Move => PointerAction::Move,
            TouchAction::Up => PointerAction::Up,
        };
        let event = PointerEvent {
            pointer: raw.pointer.max(0) as u32,
            action,
            x,
            y,
            time_s,
        };
        // Timing telemetry: how many logic steps late the render thread saw this event relative
        // to the step it belongs to (0 = in time). Summarised every 64 events for A3 calibration.
        let lag = self
            .playback
            .frame()
            .saturating_sub(event.due_frame())
            .max(0);
        self.telemetry.record(lag);
        self.tracker.push(event);
    }

    /// User calibration offset in milliseconds; applied live, mid-run included.
    pub fn set_user_offset_ms(&mut self, ms: i32) {
        self.clock.set_user_offset_s(f64::from(ms) / 1000.0);
    }

    /// Live-update the judgement sound configuration (volumes double as on/off switches).
    pub fn set_sfx_config(&mut self, sfx: SfxConfig) {
        self.sfx = sfx;
    }

    /// Mark one local one-shot voice in a judgement frame. Chord objects and a long head with
    /// a same-frame switch point share one voice, matching the viewer's frame-grouped playback.
    fn allow_local_sfx(&self, frame: i32, bit: u16) -> bool {
        if self.local_sfx_frame.get() != frame {
            self.local_sfx_frame.set(frame);
            self.local_sfx_mask.set(0);
        }
        if self.local_sfx_mask.get() & bit != 0 {
            return false;
        }
        self.local_sfx_mask.set(self.local_sfx_mask.get() | bit);
        true
    }

    /// Sound a tap or a switch point. The rival half takes the family's `rival` voice when the
    /// bank has one, else the graded tap, at `RIVAL_GAIN`; the JUST accent stays local.
    /// Returns whether the bank provided the tap.
    fn sound_tap(&self, key: &'static str, grade: Grade, rival: bool) -> bool {
        let sounded = self.sfx.hit_gain > 0.0 && {
            let gain = self.sfx.hit_gain * if rival { RIVAL_GAIN } else { 1.0 };
            if rival && self.audio.trigger_sfx("rival", gain) {
                true
            } else {
                self.audio.trigger_sfx(key, gain)
            }
        };
        if !rival && grade == Grade::Just && self.sfx.correct_gain > 0.0 {
            self.audio.trigger_sfx("hit_correct", self.sfx.correct_gain);
        }
        sounded
    }

    /// Scan new judgement events: trigger sounds for both halves and maintain the local
    /// active-hold table that drives keep loops and the KEEP caption.
    ///
    /// Sound policy (approximations marked, since the original's exact mixing is unknown):
    /// - tap/slide/head hits: graded one-shot hit_just/great/good, plus hit_correct on JUST;
    /// - the rival half sounds whether it is drawn or not: its hits take the family's `rival`
    ///   voice when the bank has one, else the graded tap, at `RIVAL_GAIN`, and never the
    ///   accent or the long-note voices (the viewer's rule). In manual play a rival hit whose
    ///   nominal arrival is within the local touch window is silent regardless of lane: the
    ///   local tap is the player's feedback, and layering the perfectly timed rival tap turns an
    ///   early/late touch into a flam. AutoPlay keeps both halves because there is no local
    ///   touch to conflict with;
    /// - manual-mode rival reflections are spawned by their source's judgement, so they are not
    ///   in the static schedule; they are queued onto the mixer timeline here, using the same
    ///   frame and the same pairing window as the scheduled rival voices;
    /// - long-note heads additionally open the `long_on` accent and the keyed `long_loop`
    ///   voice when the family ships them (exported arcade families do);
    /// - switch-point keeps replay the graded one-shot (the families ship no point sound);
    /// - a TickMiss/PointMiss or the tail ends the keep and releases the loop.
    ///
    /// Misses themselves stay silent — the absence is the feedback.
    fn sound_new_judgements(&mut self) {
        if self.playback.options().mode == Mode::Auto {
            return;
        }
        use rbsim::{EventKind, Grade};
        let frame_now = self.playback.frame();
        let note_meta = |index: usize| {
            self.playback.runtime().notes().get(index).map(|note| {
                (
                    note.kind.is_long(),
                    // body_frames covers both shapes: lol_frames for plain longs, the last
                    // switch point for switch longs (their lol_frames can be empty).
                    note.arrival() + note.body_frames() + 4,
                    note.body_frames(),
                )
            })
        };
        let events = self.playback.judgement_events();
        for event in events.iter().skip(self.sfx_cursor) {
            // Opponent source objects are already on the static schedule. Only reflections are
            // dynamic, because they exist only after their source has been judged.
            if event.player != 0 {
                let Some(note) = self.playback.runtime().notes().get(event.note_index) else {
                    continue;
                };
                if note.source_index().is_some()
                    && matches!(event.kind, EventKind::Hit | EventKind::PointKeep)
                {
                    let sounded = self.rival_reflection_sfx(event, note);
                    self.sfx_telemetry.record(true, sounded);
                }
                continue;
            }
            let hit_key = match event.grade {
                Grade::Just => Some("hit_just"),
                Grade::Great => Some("hit_great"),
                Grade::Good => Some("hit_good"),
                _ => None,
            };
            match event.kind {
                EventKind::Hit => {
                    if let Some(key) = hit_key {
                        let sounded = local_hit_bit(event.grade)
                            .is_some_and(|bit| self.allow_local_sfx(event.frame, bit))
                            && self.sound_tap(key, event.grade, false);
                        self.sfx_telemetry.record(false, sounded);
                    }
                    if hit_key.is_some() {
                        if let Some((is_long, end_frame, _)) = note_meta(event.note_index) {
                            if is_long {
                                let loop_id = format!("keep{}", event.note_index);
                                if self.sfx.hit_gain > 0.0 {
                                    if self.allow_local_sfx(event.frame, LOCAL_SFX_LONG_ON) {
                                        self.audio.trigger_sfx("long_on", self.sfx.hit_gain);
                                    }
                                    self.audio.loop_sfx(
                                        &loop_id,
                                        "long_loop",
                                        self.sfx.hit_gain * 0.8,
                                    );
                                }
                                self.active_holds
                                    .insert(event.note_index, (event.frame, end_frame));
                            }
                        }
                    }
                }
                EventKind::PointKeep => {
                    // Switch points grade with the ordinary hit windows (B table): replay the
                    // graded one-shot (the families ship no dedicated point sound). The keep
                    // loop and caption continue; a point never ends them.
                    if let Some(key) = hit_key {
                        let sounded = local_hit_bit(event.grade)
                            .is_some_and(|bit| self.allow_local_sfx(event.frame, bit))
                            && self.sound_tap(key, event.grade, false);
                        self.sfx_telemetry.record(false, sounded);
                    }
                }
                EventKind::TickKeep => {
                    // Extend nothing; the end frame already covers the body. The loop and the
                    // caption live as long as the entry stays in the table.
                    let _ = frame_now;
                }
                EventKind::TickMiss | EventKind::PointMiss => {
                    // Neither ends the body: tick misses only occur for a missed head (which
                    // has no loop), and a missed switch point lets the body continue into its
                    // next segment. The final point's time-based expiry ends the loop.
                    let _ = frame_now;
                }
                EventKind::TailKeep | EventKind::TailMiss => {
                    if self.active_holds.remove(&event.note_index).is_some() {
                        self.audio
                            .release_sfx_loop(&format!("keep{}", event.note_index));
                        if event.kind == EventKind::TailKeep
                            && self.sfx.hit_gain > 0.0
                            && self.allow_local_sfx(event.frame, LOCAL_SFX_LONG_END)
                        {
                            self.audio.trigger_sfx("long_end", self.sfx.hit_gain);
                        }
                    }
                }
                EventKind::HeadMiss | EventKind::AutoMiss => {
                    self.active_holds.remove(&event.note_index);
                }
            }
        }
        self.sfx_cursor = events.len();
        // Time-based expiry: the tail event can be absent when the keep broke silently, so
        // entries also die at their body end frame.
        let expired: Vec<usize> = self
            .active_holds
            .iter()
            .filter(|(_, (_, end))| frame_now > *end)
            .map(|(index, _)| *index)
            .collect();
        for index in expired {
            self.active_holds.remove(&index);
            self.audio.release_sfx_loop(&format!("keep{index}"));
        }
    }

    /// Queue one dynamic rival reflection tap on the mixer timeline.
    ///
    /// Reflections belong to the opponent half, so their one-shots share the mixer timeline with
    /// the pre-scheduled rival voices and the song instead of using the local SoundPool path.
    /// The manual pairing window still applies; same-frame reflections share one attack.
    fn rival_reflection_sfx(
        &self,
        event: &rbsim::JudgementEvent,
        note: &rbsim::RuntimeNote,
    ) -> bool {
        if self.sfx.hit_gain <= 0.0 {
            return false;
        }
        let nominal = match event.kind {
            rbsim::EventKind::Hit => note.arrival(),
            _ => event.frame,
        };
        if self
            .local_sound_frames
            .as_ref()
            .is_some_and(|frames| frames.has_pair(nominal))
        {
            return false;
        }
        if self.reflection_sfx_frame.get() == event.frame {
            return false;
        }
        let stream_seconds = time_at_frame(event.frame) + self.lead_s;
        if !stream_seconds.is_finite() || stream_seconds < 0.0 {
            return false;
        }
        self.reflection_sfx_frame.set(event.frame);
        let stream_frame = (stream_seconds * f64::from(self.audio.sample_rate())).round() as u64;
        let gain = self.sfx.hit_gain * RIVAL_GAIN;
        self.audio.schedule_sfx("rival", gain, stream_frame)
            || self.audio.schedule_sfx("hit_just", gain, stream_frame)
    }

    fn schedule_autoplay_sfx(&self) {
        if self.scheduled_sfx.is_empty() {
            return;
        }
        let rate = self.audio.sample_rate();
        for entry in &self.scheduled_sfx {
            let stream_seconds = time_at_frame(entry.frame) + self.lead_s;
            if !stream_seconds.is_finite() || stream_seconds < 0.0 {
                continue;
            }
            let stream_frame = (stream_seconds * f64::from(rate)).round() as u64;
            match &entry.action {
                ScheduledAction::OneShot {
                    key,
                    fallback,
                    layer,
                } => {
                    let gain = match layer {
                        ScheduledLayer::Hit { rival } => {
                            self.sfx.hit_gain * if *rival { RIVAL_GAIN } else { 1.0 }
                        }
                        ScheduledLayer::Correct => self.sfx.correct_gain,
                    };
                    if gain > 0.0 && !self.audio.schedule_sfx(key, gain, stream_frame) {
                        if let Some(fallback) = fallback {
                            self.audio.schedule_sfx(fallback, gain, stream_frame);
                        }
                    }
                }
                ScheduledAction::LoopStart { key, layer } => {
                    let loop_id = format!("keep{}", entry.note_index);
                    let gain = match layer {
                        ScheduledLayer::Hit { rival } => {
                            self.sfx.hit_gain * if *rival { RIVAL_GAIN } else { 1.0 } * 0.8
                        }
                        ScheduledLayer::Correct => 0.0,
                    };
                    if gain > 0.0 {
                        self.audio
                            .schedule_loop_sfx(&loop_id, key, gain, stream_frame);
                    }
                }
                ScheduledAction::LoopEnd => {
                    self.audio
                        .release_sfx_loop_at(&format!("keep{}", entry.note_index), stream_frame);
                }
            }
        }
    }

    /// Feed new audio anchors, map `now_ns` (CLOCK_MONOTONIC) to chart time and step the simulation.
    pub fn advance(&mut self, now_ns: MonotonicNs) {
        if self.phase != Phase::Playing {
            return;
        }
        if let Some(anchor) = self.audio.latest_anchor() {
            if self.rebase_clock_on_anchor {
                self.rebase_clock_on_anchor = false;
                self.clock.reset();
            }
            self.clock.anchor(anchor);
        }
        let Some(t) = self.clock.chart_time(now_ns) else {
            return;
        };
        // A DAC correction or a live offset change can cross a logic-step
        // boundary backwards. Seeking would discard the player's input history.
        // Keep the last presented step until the adjusted clock catches up.
        if self.chart_t.is_some_and(|last| t < last) {
            return;
        }
        self.chart_t = Some(t);
        self.playback
            .advance_to_with_input(t, Some(&mut self.tracker));
        self.sound_new_judgements();
        let failed_out = self
            .playback
            .failed_age()
            .is_some_and(|age| age >= FAILED_SHUTTER_FRAMES);
        if t >= self.playback.end_time() || failed_out {
            self.phase = Phase::Ended;
            self.result = self.playback.game_state().map(|state| FinishedResult {
                collection: None,
                rate: rbsim::score::ResultRate::from_achievement(state.achievement),
                opponent_rate: rbsim::score::ResultRate::from_achievement(
                    state.opponent_achievement,
                ),
                normal_clear: state.normal_clear,
                started_ns: now_ns,
                entrance_skipped: false,
            });
            // AutoPlay is machine play: every judgement is a perfect hit, so persisting the
            // Just Collection progress or the result would corrupt the player's records.
            if self.playback.options().mode != Mode::Auto {
                if let Some(saved) = &mut self.collection {
                    match saved.finish(&self.playback) {
                        Ok(collection) => {
                            if let Some(result) = &mut self.result {
                                result.collection = Some(collection);
                            }
                        }
                        Err(error) => log::warn!("cannot save Just Collection record: {error}"),
                    }
                    self.playback
                        .set_collection_record(&saved.record, saved.enabled);
                }
            }
        }
    }

    pub fn scene(&self) -> Scene {
        let mut scene = self.playback.scene_with_caption_rows(true);
        if self.phase == Phase::Ready {
            scene.ready_tick = None;
            scene.background_alpha_percent = 100;
            scene.judge_line_center_percent = 100;
            scene.judge_line_glow_percent = 100;
        }
        scene
    }

    pub fn render_scene(&mut self) -> &Scene {
        let previous = self.render_scene.take();
        let mut scene = self
            .playback
            .scene_with_caption_rows_reusing(true, previous);
        if self.phase == Phase::Ready {
            scene.ready_tick = None;
            scene.background_alpha_percent = 100;
            scene.judge_line_center_percent = 100;
            scene.judge_line_glow_percent = 100;
        }
        self.render_scene.insert(scene)
    }

    /// The result timeline keeps its own 60 Hz clock after chart playback stops.
    pub fn result_animation(&self, now_ns: MonotonicNs) -> Option<(usize, i32)> {
        let result = self.result?;
        let tick = now_ns.saturating_sub(result.started_ns).saturating_mul(60) / 1_000_000_000;
        Some((result.rate.rank(), tick.min(i32::MAX as u128) as i32))
    }

    pub fn opponent_result_rank(&self) -> usize {
        self.result.map_or(0, |r| r.opponent_rate.rank())
    }

    /// : the ordinary result title uses the difficulty-adjusted clear gauge.
    pub fn result_is_clear(&self) -> bool {
        self.result.is_some_and(|result| result.normal_clear)
    }

    pub fn skip_result_entrance(&mut self, now_ns: MonotonicNs) {
        if let (Some((_, tick)), Some(result)) =
            (self.result_animation(now_ns), self.result.as_mut())
        {
            result.entrance_skipped |= tick >= RESULT_ENTRANCE_LEAD;
        }
    }

    pub fn result_entrance_tick(&self, result_tick: i32, frames: usize) -> i32 {
        let last = frames.saturating_sub(1).min(i32::MAX as usize) as i32;
        if self.result.is_some_and(|r| r.entrance_skipped) {
            last
        } else {
            (result_tick - RESULT_ENTRANCE_LEAD).clamp(0, last)
        }
    }

    /// Full-fidelity snapshot for visual debugging: the playback inputs (they fully determine
    /// the deterministic scene), the chart time, and every visible object with its runtime
    /// entry/target points. A host-side replay with the same inputs must reproduce the same
    /// positions bit for bit; any mismatch means the device is not running the inputs it
    /// reports, and any match means remaining visual differences are in the renderer alone.
    pub fn debug_json(&self) -> String {
        let options = self.playback.options();
        let scene = self.playback.scene();
        let notes: Vec<serde_json::Value> = scene
            .notes
            .iter()
            .map(|n| {
                let runtime = self.playback.runtime().notes().get(n.index as usize);
                serde_json::json!({
                    "index": n.index,
                    "x": n.x,
                    "y": n.y,
                    "c0": n.c0,
                    "top": n.top,
                    "local": n.local,
                    "kind": n.kind,
                    "head_done": n.head_done,
                    "waiting": n.waiting,
                    "entry": runtime.map(|note| note.entry),
                    "target": runtime.map(|note| note.target_point()),
                    "final_slot": runtime.map(|note| note.final_slot),
                    "route_side": runtime.map(|note| note.route_side),
                })
            })
            .collect();
        serde_json::json!({
            "title": self.title,
            "artist": self.artist,
            "difficulty": self.difficulty,
            "player_side": options.player_side,
            "seed": options.seed,
            "hi_speed": options.hi_speed,
            "mode": options.mode.as_str(),
            "show_opponent": options.show_opponent,
            "gauge": options.gauge_mode.as_str(),
            "chart_time": (self.chart_time() * 1_000_000.0).round() / 1_000_000.0,
            "playback_frame": self.playback.frame(),
            "surface": [self.surface.0, self.surface.1],
            "notes": notes,
        })
        .to_string()
    }

    /// Snapshot for the HUD, in the JSON shape the Kotlin side parses.
    pub fn state_json(&self) -> String {
        self.state_json_for_hud(false, |_| false)
    }

    pub fn state_json_for_hud(
        &self,
        counts_in_field: bool,
        rendered: impl Fn(Grade) -> bool,
    ) -> String {
        self.state_json_for_field(0, counts_in_field, (false, false), [false; 4], 0, rendered)
    }

    /// `session` is the load serial the shell reports with every snapshot.
    pub(crate) fn state_json_for_field(
        &self,
        session: u64,
        counts_in_field: bool,
        (score_in_field, combo_in_field): (bool, bool),
        [rank_art, record_art, title_art, rival_art]: [bool; 4],
        entrance_frames: usize,
        rendered: impl Fn(Grade) -> bool,
    ) -> String {
        let state = self.playback.game_state();
        let counters = state.as_ref().map(|s| s.counters[0]).unwrap_or([0; 5]);
        // One head judgement per object; KEEP counts long-note ticks, not objects.
        let judged = counters[Grade::Just.index()]
            + counters[Grade::Great.index()]
            + counters[Grade::Good.index()]
            + counters[Grade::Miss.index()];
        // Every object the local player judges, reflected and generated ones included.
        let local_objects = self.local_objects;
        // A caption slot lives on the chart clock for 30 steps.
        // The presenter draws scored captions. A session without a surface can still report their text.
        let captions: Vec<_> = self.playback.captions(true).collect();
        let judgements: Vec<_> = captions
            .iter()
            .filter_map(|caption| {
                let note = self.playback.runtime().note(caption.note);
                if !note.is_local() || rendered(caption.grade) {
                    return None;
                }
                Some(serde_json::json!({
                    "frame": caption.frame,
                    "note": caption.note,
                    "grade": caption.grade.as_str(),
                    "x": caption.ring_x(),
                    "y": note.target_point().1,
                    "line_y": note.geo.judge_line(note.route_side),
                    "aux_y": note.geo.aux_line(note.route_side),
                }))
            })
            .collect();
        // Ordinary KEEP follows contact, which can disappear and restart without a scored
        // event. The switch's persistent caption spans its alternating press/release phases.
        let keeps: Vec<serde_json::Value> = self
            .playback
            .held_longs()
            .chain(
                self.active_holds
                    .keys()
                    .map(|&i| self.playback.runtime().note(i))
                    .filter(|note| note.is_switch_long()),
            )
            .filter(|note| {
                !captions
                    .iter()
                    .any(|c| c.grade == Grade::Keep && c.note == note.index)
            })
            .map(|note| {
                let (target_x, target_y) = note.target_point();
                serde_json::json!({
                    "note": note.index,
                    "x": snap_to_judge_ring(target_x),
                    "y": target_y,
                    "line_y": note.geo.judge_line(note.route_side),
                    "aux_y": note.geo.aux_line(note.route_side),
                })
            })
            .collect();
        // writes two independent result records. Dual play aggregates
        // both chart halves into player zero and has no separate rival result.
        let rival = self.result.zip(state.as_ref()).filter(|_| self.player_side() != 2)
            .map(|(r, s)| serde_json::json!({
                "score": s.score_target[1], "max_combo": s.max_combo[1],
                "judgement_units": s.judgement_units[1], "reflec_launches": s.reflec_launches[1],
                "reflec_limit": s.reflec_limit[1], "counters": s.counters[1],
                "rate": r.opponent_rate.basis_points(), "rank": r.opponent_rate.rank_name(),
                "rank_art": rival_art,
            }));
        // The serial is written after the literal: one more key in it overflows the
        // recursion budget of the `json!` macro.
        let mut state = serde_json::json!({
            "collection": self.result.and_then(|r| r.collection),
            "autoplay": self.playback.options().mode == Mode::Auto,
            "phase": self.phase,
            "playing": self.phase == Phase::Playing,
            "ended": self.phase == Phase::Ended,
            "t": (self.chart_time() * 1000.0).round() / 1000.0,
            "frame": self.playback.frame(),
            "score": state.as_ref().map_or(0, |s| s.score_target[0]),
            "combo": state.as_ref().map(|s| s.combo[0]).unwrap_or(0),
            "max_combo": state.as_ref().map(|s| s.max_combo[0]).unwrap_or(0),
            "judgement_units": state.as_ref().map_or(0, |s| s.judgement_units[0]),
            "reflec_launches": state.as_ref().map_or(0, |s| s.reflec_launches[0]),
            "reflec_limit": state.as_ref().map_or(0, |s| s.reflec_limit[0]),
            "gauge": state.as_ref().map(|s| s.gauge[0]).unwrap_or(0),
            "gauge_max": GAUGE_MAX,
            "achievement": state.as_ref().map_or(0.0, |s| s.achievement),
            "result_rate": self.result.map(|r| r.rate.basis_points()),
            "result_rank": self.result.map(|r| r.rate.rank_name()),
            "result_rank_art": rank_art,
            "result_side": self.player_side(),
            "rival": rival,
            "result_record_art": record_art,
            "result_title_art": title_art,
            "result_start_ns": self.result.map(|r| r.started_ns as u64),
            "result_entrance_frames": entrance_frames,
            "result_entrance_lead": RESULT_ENTRANCE_LEAD,
            "result_entrance_skipped": self.result.is_some_and(|r| r.entrance_skipped),
            "counts_in_field": counts_in_field,
            "score_in_field": score_in_field,
            "combo_in_field": combo_in_field,
            "display_score": state.as_ref().map_or(0, |s| s.display_score[0]),
            "normal_clear": state.as_ref().is_some_and(|s| s.normal_clear),
            "just": counters[Grade::Just.index()],
            "great": counters[Grade::Great.index()],
            "good": counters[Grade::Good.index()],
            "keep": counters[Grade::Keep.index()],
            "miss": counters[Grade::Miss.index()],
            // Judged heads so far; reflections the opponent sends back can push this past
            // `total`, which counts the chart's own local objects.
            "objects": judged,
            "total": local_objects,
            "judgements": judgements,
            "keeps": keeps,
        });
        state["session"] = session.into();
        state["judge_area_percent"] = self.judge_area_percent.into();
        state.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart_with(bpm: f64, note: serde_json::Value) -> rbchart::Chart {
        let chart = serde_json::json!({
            "header": 1179009618u32,
            "type": 20,
            "startbpm": bpm,
            "length": 6000,
            "numnotes": 1,
            "numbpmchanges": 0,
            "numgeneratednotes": 1,
            "numsopoints": 0,
            "notes": [note],
            "bpmchanges": [],
            "sopoints": []
        });
        rbchart::Chart::from_json(&chart.to_string()).unwrap()
    }

    fn note_json(istop: u8, position: i16) -> serde_json::Value {
        serde_json::json!({
            "starttime": 0,
            "flytime": 2300,
            "id": 0,
            "source": -1,
            "numreflectnotes": 0,
            "reflectnotes": [],
            "numalsoreflectednotes": 0,
            "side": 0,
            "istop": istop,
            "type": 0,
            "lolength": 0,
            "position": position,
            "isset": 0,
            "magicnumber": 16,
            "chainlastid": -1,
            "chainnextid": -1,
            "chainid": 0,
            "chaindeltatime": 0
        })
    }

    fn dual_frames(chart: rbchart::Chart, judge_area_percent: u16) -> (LocalSoundFrames, i32) {
        let options = Options {
            player_side: 2,
            show_opponent: true,
            mode: Mode::Game,
            judge_area_percent,
            ..Options::default()
        };
        let playback = Playback::new(chart, options).unwrap();
        assert_eq!(playback.runtime().note(0).route_side, 0);
        let arrival = playback.runtime().note(0).arrival();
        (LocalSoundFrames::collect(&playback), arrival)
    }

    #[test]
    fn dual_upper_half_lanes_mirror_the_bottom_touch_window() {
        let (frames, arrival) = dual_frames(chart_with(120.0, note_json(0, 3)), 100);
        assert_eq!(arrival, 138);
        assert!(frames.has_pair(arrival - 22));
        assert!(frames.has_pair(arrival + 19));
        assert!(!frames.has_pair(arrival - 23));
        assert!(!frames.has_pair(arrival + 20));
    }

    #[test]
    fn dual_upper_half_top_objects_use_the_half_height_window() {
        let (frames, arrival) = dual_frames(chart_with(120.0, note_json(1, 0)), 100);
        assert_eq!(arrival, 138);
        assert!(frames.has_pair(arrival - 23));
        assert!(frames.has_pair(arrival + 23));
        assert!(!frames.has_pair(arrival - 24));
        assert!(!frames.has_pair(arrival + 24));
    }

    #[test]
    fn top_guard_window_scales_with_the_judge_area() {
        let (frames, arrival) = dual_frames(chart_with(120.0, note_json(1, 0)), 150);
        assert_eq!(arrival, 138);
        assert!(frames.has_pair(arrival - 32));
        assert!(frames.has_pair(arrival + 32));
        assert!(!frames.has_pair(arrival - 33));
        assert!(!frames.has_pair(arrival + 33));
    }
}
