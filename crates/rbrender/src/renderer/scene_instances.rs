//! Scene-to-instance projection for the wgpu renderer.
//!
//! The renderer owns GPU resources and frame submission. This module owns the temporary indexes
//! needed to turn one playback scene into ordered draw instances, so scene interpretation does not
//! become renderer state.

use rbviewer_core::{Scene, SceneJudgeOutline};
use rustc_hash::FxHashMap;

use super::note_animation::NoteClips;
use super::notes::{push_chain_links, push_douji_rings, push_note};
use super::primitives::{
    push_rect, push_rotated_rect, push_rotated_rect_trig, push_sprite_rotated,
};
use super::skin::HotRole;
use super::{Instance, Skin, VisualStyle};

pub(super) struct SceneInstanceBuilder {
    visible_notes: FxHashMap<u32, usize>,
    visible_note_indices: Vec<u32>,
    beam_group_indices: FxHashMap<(u8, bool, i32), usize>,
    beam_groups: Vec<Vec<(f32, f32)>>,
    collection_note_indices: Vec<usize>,
    chain_note_indices: [Vec<usize>; 2],
}

impl SceneInstanceBuilder {
    pub(super) fn new() -> Self {
        Self {
            visible_notes: FxHashMap::default(),
            visible_note_indices: Vec::new(),
            beam_group_indices: FxHashMap::default(),
            beam_groups: Vec::new(),
            collection_note_indices: Vec::new(),
            chain_note_indices: [Vec::new(), Vec::new()],
        }
    }

    fn rebuild_visible_notes(&mut self, notes: &[rbviewer_core::SceneNote]) {
        self.visible_notes.clear();
        self.visible_note_indices.clear();
        self.visible_notes.reserve(notes.len());
        self.visible_note_indices.reserve(notes.len());
        for (index, note) in notes.iter().enumerate() {
            self.visible_notes.insert(note.index, index);
            self.visible_note_indices.push(note.index);
        }
    }

    pub(super) fn push_scene_instances(
        &mut self,
        out: &mut Vec<Instance>,
        scene: &Scene,
        surface_srgb: bool,
        skin: Option<&Skin>,
        clips: NoteClips,
        style: VisualStyle,
    ) -> std::ops::Range<u32> {
        clips.stage_damage(out, scene.stage_damage, skin, surface_srgb);
        for &flash in &scene.wall_reflections {
            clips.wall_reflection(out, flash);
        }
        if style.lane_guide {
            push_lane_guides(out, scene, surface_srgb, skin, clips);
        }
        self.collection_note_indices.clear();
        self.beam_group_indices.clear();
        self.chain_note_indices[0].clear();
        self.chain_note_indices[1].clear();
        let group_beams = style.beam_color.is_some();
        let mut has_chain = false;
        let mut visible_stable = self.visible_note_indices.len() == scene.notes.len();
        for (index, note) in scene.notes.iter().enumerate() {
            visible_stable &= !visible_stable || self.visible_note_indices[index] == note.index;
            if note.chain_next >= 0 {
                has_chain = true;
                self.chain_note_indices[usize::from(note.red)].push(index);
            }
            if note.collection_head.is_some() || !note.collection_points.is_empty() {
                self.collection_note_indices.push(index);
            }
            if group_beams {
                // In dual play both halves are local. Group by screen half, TOP and
                // remaining steps; adding the common scene frame does not change equality.
                let key = (note.route_side, note.top, note.c0);
                let next = self.beam_group_indices.len();
                let group = *self.beam_group_indices.entry(key).or_insert(next);
                if group == self.beam_groups.len() {
                    self.beam_groups.push(Vec::new());
                }
                self.beam_groups[group].push((note.x, note.y));
            }
        }
        if has_chain {
            if !visible_stable {
                self.rebuild_visible_notes(&scene.notes);
            }
            push_chain_links(
                out,
                scene,
                surface_srgb,
                skin,
                &self.visible_notes,
                &self.chain_note_indices[0],
                &self.chain_note_indices[1],
            );
        }
        clips.reflec_flights(out, scene, skin, surface_srgb);

        if let Some(beam_rgb) = style.beam_color {
            for group in &mut self.beam_groups[..self.beam_group_indices.len()] {
                group.sort_by(|a, b| a.0.total_cmp(&b.0));
                for &[(x0, y0), (x1, y1)] in group.array_windows() {
                    push_beam(out, x0, y0, x1, y1, beam_rgb, surface_srgb);
                }
                group.clear();
            }
        }
        if style.judge_area_overlay {
            for zone in &scene.judge_zones {
                push_judge_zone(out, zone.rect, surface_srgb);
            }
            for outline in &scene.judge_outlines {
                push_judge_outline(out, outline, surface_srgb);
            }
        }
        for note in &scene.notes {
            push_note(out, note, surface_srgb, skin, style.object_scale, clips);
            if note.simultaneous_ring || !note.switch_rings.is_empty() {
                push_douji_rings(
                    out,
                    note,
                    skin,
                    surface_srgb,
                    style.object_scale,
                    style.multi_fx,
                );
            }
        }
        for &index in &self.collection_note_indices {
            let note = &scene.notes[index];
            super::notes::push_collection_marks(
                out,
                note,
                clips,
                skin,
                style.object_scale,
                surface_srgb,
            );
        }
        super::reflec::particles(
            out,
            &scene.reflec_particles,
            scene.frame,
            skin,
            surface_srgb,
        );
        for impact in &scene.impacts {
            clips.impact(
                out,
                impact,
                style.alternate_hits[usize::from(impact.upper)],
                skin,
                surface_srgb,
            );
        }
        for caption in &scene.captions {
            clips.caption(out, scene, caption, style.caption_layout, skin);
        }
        clips.stage_overlays(out, scene, style.frame_style, skin, surface_srgb)
    }
}

/// Corner-bracket colour, stroke and arm length of a judgement zone box.
const ZONE_EDGE: [f32; 4] = [1.0, 0.78, 0.20, 0.5];
const ZONE_WIDTH: f32 = 2.0;
const ZONE_ARM: f32 = 20.0;

/// The four corner brackets of a rectangle (`[x0, x1, y0, y1]`): two short ticks per corner
/// marking the exact extents with a fraction of the ink of a full outline. Neighbouring lane
/// zones overlap by design; full box edges would cross the whole field in a gold grid, while
/// the corners still show every rectangle's size and position at a glance.
fn push_corners(
    out: &mut Vec<Instance>,
    rect: [f32; 4],
    color: [f32; 4],
    width: f32,
    arm: f32,
    surface_srgb: bool,
) {
    let [x0, x1, y0, y1] = rect;
    let (hw, ha) = (width * 0.5, arm * 0.5);
    for (x, y, dx, dy) in [
        (x0, y0, 1.0, 1.0),
        (x1, y0, -1.0, 1.0),
        (x0, y1, 1.0, -1.0),
        (x1, y1, -1.0, -1.0),
    ] {
        push_rect(
            out,
            x + dx * ha,
            y + dy * hw,
            arm,
            width,
            0.0,
            color,
            surface_srgb,
        );
        push_rect(
            out,
            x + dx * hw,
            y + dy * ha,
            width,
            arm,
            0.0,
            color,
            surface_srgb,
        );
    }
}

/// One fixed touch-judgement zone (`Scene::judge_zones`, inclusive pixels `[x0, x1, y0, y1]`):
/// gold corner brackets at the rectangle's corners, drawn under the notes. Product
/// extension — the arcade never draws these zones. Each rectangle is the judgement's own
/// rectangle for an ordinary tap on its arrival point (`rbsim::judge_zones`); it is not the
/// rectangle of a long note or a slide.
fn push_judge_zone(out: &mut Vec<Instance>, rect: [i32; 4], surface_srgb: bool) {
    let [x0, x1, y0, y1] = rect;
    let (x0, x1, y0, y1) = (x0 as f32, x1 as f32, y0 as f32, y1 as f32);
    let arm = ZONE_ARM.min((x1 - x0) * 0.3).min((y1 - y0) * 0.3).max(0.0);
    push_corners(
        out,
        [x0, x1, y0, y1],
        ZONE_EDGE,
        ZONE_WIDTH,
        arm,
        surface_srgb,
    );
}

/// Colour, stroke and arm length of the outline brackets: a long note's rectangle, a slide's.
const OUTLINE_LONG: [f32; 4] = [1.0, 1.0, 1.0, 0.35];
const OUTLINE_SLIDE: [f32; 4] = [0.62, 0.86, 1.0, 0.35];
const OUTLINE_WIDTH: f32 = 1.5;
const OUTLINE_ARM: f32 = 16.0;

/// One bracketed outline (`Scene::judge_outlines`): the rectangle a press is judged in for a
/// long note or a slide standing on its arrival point, marked with corner brackets in the
/// same quiet style as the tap zones. Product extension — the arcade never draws these;
/// `rbsim::judge_outlines` derives each from the judgement.
fn push_judge_outline(out: &mut Vec<Instance>, outline: &SceneJudgeOutline, surface_srgb: bool) {
    let [x0, x1, y0, y1] = outline.rect;
    let (x0, x1, y0, y1) = (x0 as f32, x1 as f32, y0 as f32, y1 as f32);
    let color = if outline.long {
        OUTLINE_LONG
    } else {
        OUTLINE_SLIDE
    };
    let arm = OUTLINE_ARM
        .min((x1 - x0) * 0.3)
        .min((y1 - y0) * 0.3)
        .max(0.0);
    push_corners(
        out,
        [x0, x1, y0, y1],
        color,
        OUTLINE_WIDTH,
        arm,
        surface_srgb,
    );
}

fn push_lane_guides(
    out: &mut Vec<Instance>,
    scene: &Scene,
    surface_srgb: bool,
    skin: Option<&Skin>,
    clips: NoteClips,
) {
    // : seeks into a 60-step cycle. Four stationary arrow
    // positions light successively; each has the same 36-step opacity envelope.
    const ARROW: [u8; 36] = [
        0, 29, 58, 87, 117, 145, 174, 203, 196, 189, 182, 175, 168, 161, 154, 147, 140, 133, 127,
        120, 112, 105, 98, 91, 84, 77, 70, 63, 56, 49, 42, 35, 28, 21, 14, 7,
    ];
    const COLUMN: [u8; 31] = [
        152, 154, 156, 157, 159, 161, 162, 164, 166, 167, 169, 171, 173, 174, 176, 178, 179, 181,
        183, 185, 186, 188, 190, 191, 193, 195, 196, 198, 200, 202, 203,
    ];
    for guide in &scene.top_assists {
        if guide.alpha_percent <= 0 {
            continue;
        }
        let alpha = guide.alpha_percent as f32 / 100.0;
        let x = guide.x as f32;
        let (line, direction, angle) = if guide.upper {
            (scene.geo.line_opponent as f32, 1.0, std::f32::consts::PI)
        } else {
            (scene.geo.line_local as f32, -1.0, 0.0)
        };
        if clips.sprite(
            out,
            crate::animation::Role::TopAssistBeam,
            (x, line),
            guide.tick,
            1.0,
            angle,
            alpha,
        ) {
            continue;
        }
        let texture = |out: &mut Vec<Instance>, role, y, w, h, opacity| {
            let Some((sk, sprite)) = skin.and_then(|sk| Some((sk, sk.hot(role)?))) else {
                return false;
            };
            push_sprite_rotated(
                out,
                x,
                y,
                w,
                h,
                sprite,
                sk.atlas_w,
                sk.atlas_h,
                [1.0, 1.0, 1.0, opacity],
                surface_srgb,
                angle,
                true,
            );
            true
        };
        let tick = guide.tick.rem_euclid(60);
        let y = line + 148.0 * direction;
        let opacity = alpha * f32::from(COLUMN[tick.min(60 - tick) as usize]) / 255.0;
        if !texture(out, HotRole::TopAssistBg, y, 74.0, 200.0, opacity) {
            push_rect(
                out,
                x,
                y,
                74.0,
                200.0,
                0.0,
                [0.0, 0.65, 0.04, opacity * 0.6],
                surface_srgb,
            );
            out.last_mut().unwrap().flags |= 8;
        }
        for index in 0..4 {
            let age = tick - index * 8;
            let Some(&level) = ARROW.get(age as usize).filter(|&&level| level != 0) else {
                continue;
            };
            let y = line + (45 + index * 56) as f32 * direction;
            let opacity = alpha * f32::from(level) / 255.0;
            if !texture(out, HotRole::TopAssistLine, y, 68.0, 62.0, opacity) {
                let color = [0.16, 0.67, 0.16, opacity];
                let start = out.len();
                push_rect(
                    out,
                    x,
                    y - direction * 5.0,
                    7.0,
                    40.0,
                    2.0,
                    color,
                    surface_srgb,
                );
                for side in [-1.0, 1.0] {
                    push_rotated_rect(
                        out,
                        x + side * 14.0,
                        y + direction * 13.0,
                        7.0,
                        39.0,
                        1.0,
                        color,
                        surface_srgb,
                        -direction * side * std::f32::consts::FRAC_PI_4,
                    );
                }
                for part in &mut out[start..] {
                    part.flags |= 8;
                }
            }
        }
    }
}

/// One segment of the simultaneous-press connecting beam: a hot pink core over a wider soft
/// glow, both rotated rects between the two object centres. Colours are a self-drawn
/// approximation of the arcade's pink beam (the exact glow curve is not sampled).
fn push_beam(
    out: &mut Vec<Instance>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    rgb: [f32; 3],
    surface_srgb: bool,
) {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return;
    }
    let sin = dx / len;
    let cos = dy / len;
    push_rotated_rect_trig(
        out,
        cx,
        cy,
        7.0,
        len,
        3.5,
        [rgb[0], rgb[1], rgb[2], 0.35],
        surface_srgb,
        sin,
        cos,
    );
    push_rotated_rect_trig(
        out,
        cx,
        cy,
        2.6,
        len,
        1.3,
        [
            (rgb[0] + 0.35).min(1.0),
            (rgb[1] + 0.30).min(1.0),
            (rgb[2] + 0.30).min(1.0),
            0.85,
        ],
        surface_srgb,
        sin,
        cos,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MultiFx;
    use rbviewer_core::scene::TopAssist;
    use rbviewer_core::scene::{Scene, SceneGeo};
    use rbviewer_core::{Mode, Options, Playback, SceneJudgeZone};
    use std::time::Instant;

    #[test]
    fn visible_note_lookup_refreshes_after_reordering() {
        let mut playback = Playback::from_json(
            include_str!("../../../../viewer/tests/fixtures/synthetic.json"),
            Options {
                mode: Mode::Preview,
                ..Options::default()
            },
        )
        .unwrap();
        playback.advance_to(1.0);
        let mut scene = playback.scene();
        assert!(scene.notes.len() > 1);
        scene.notes[0].chain_next = scene.notes[1].index as i32;

        let mut builder = SceneInstanceBuilder::new();
        builder.rebuild_visible_notes(&scene.notes);
        for (index, note) in scene.notes.iter().enumerate() {
            assert_eq!(builder.visible_notes.get(&note.index), Some(&index));
        }

        let mut reordered = scene.notes.clone();
        reordered.reverse();
        builder.rebuild_visible_notes(&reordered);
        for (index, note) in reordered.iter().enumerate() {
            assert_eq!(builder.visible_notes.get(&note.index), Some(&index));
        }
    }

    #[test]
    fn chain_indices_preserve_scene_order_per_colour() {
        let mut playback = Playback::from_json(
            include_str!("../../../../viewer/tests/fixtures/synthetic.json"),
            Options {
                mode: Mode::Preview,
                ..Options::default()
            },
        )
        .unwrap();
        playback.advance_to(1.0);
        let mut scene = playback.scene();
        let source = scene.notes[0].clone();
        scene.notes = (0..6)
            .map(|index| {
                let mut note = source.clone();
                note.index = index;
                note.red = index % 2 == 1;
                note.chain_next = -1;
                note.x = 100.0 + index as f32 * 80.0;
                note.y = 500.0;
                note
            })
            .collect();
        scene.notes[0].chain_next = 4;
        scene.notes[1].chain_next = 5;
        scene.notes[2].chain_next = 4;
        scene.notes[3].chain_next = 5;

        let mut builder = SceneInstanceBuilder::new();
        let mut out = Vec::new();
        builder.push_scene_instances(
            &mut out,
            &scene,
            false,
            Some(&Skin::builtin()),
            NoteClips(None),
            VisualStyle {
                frame_style: 0,
                object_scale: 1.0,
                caption_layout: None,
                multi_fx: MultiFx::Standard,
                alternate_hits: [false; 2],
                lane_guide: false,
                judge_area_overlay: false,
                beam_color: None,
            },
        );
        assert_eq!(builder.chain_note_indices[0], [0, 2]);
        assert_eq!(builder.chain_note_indices[1], [1, 3]);
    }

    #[test]
    #[ignore = "release-mode renderer cache microbenchmark"]
    fn visible_note_lookup_cache_microbenchmark() {
        let mut playback = Playback::from_json(
            include_str!("../../../../viewer/tests/fixtures/synthetic.json"),
            Options {
                mode: Mode::Preview,
                ..Options::default()
            },
        )
        .unwrap();
        playback.advance_to(1.0);
        let base = playback.scene().notes;
        assert!(!base.is_empty());
        let copies = 200_usize.div_ceil(base.len());
        let mut notes = Vec::with_capacity(copies * base.len());
        for copy in 0..copies {
            for (index, source) in base.iter().enumerate() {
                let mut note = source.clone();
                note.index = (copy * base.len() + index) as u32;
                note.chain_next = -1;
                notes.push(note);
            }
        }
        notes[0].chain_next = notes[1].index as i32;
        let iterations = 20_000;
        let mut baseline = FxHashMap::with_capacity_and_hasher(notes.len(), Default::default());
        let start = Instant::now();
        for _ in 0..iterations {
            baseline.clear();
            baseline.extend(
                notes
                    .iter()
                    .enumerate()
                    .map(|(index, note)| (note.index, index)),
            );
            std::hint::black_box(&baseline);
        }
        let baseline_ns = start.elapsed().as_nanos() / iterations;

        let mut builder = SceneInstanceBuilder::new();
        builder.rebuild_visible_notes(&notes);
        let start = Instant::now();
        for _ in 0..iterations {
            let stable = builder.visible_note_indices.len() == notes.len()
                && builder
                    .visible_note_indices
                    .iter()
                    .zip(&notes)
                    .all(|(index, note)| *index == note.index);
            std::hint::black_box((stable, &builder.visible_notes));
        }
        let cached_ns = start.elapsed().as_nanos() / iterations;
        println!("map_rebuild={baseline_ns} ns/frame cached_indices={cached_ns} ns/frame");
    }

    fn scene_with(top_assists: Vec<TopAssist>) -> Scene {
        Scene {
            difficulty: rbviewer_core::Difficulty::Basic,
            frame: 0,
            time_s: 0.0,
            bpm: 120.0,
            beat_pulse: 1.0,
            judge_line_glow_percent: 100,
            judge_line_center_percent: 100,
            speed: 1.0,
            geo: SceneGeo::default(),
            opponent_gauge: 0,
            display_gauges: None,
            gauge_mode: rbviewer_core::scene::GaugeMode::Standard,
            life: [rbviewer_core::scene::Life::default(); 2],
            failed_age: None,
            bigbang_hit_age: None,
            score_readouts: [None; 2],
            clear_display: 0,
            judge_counts: [0; 5],
            achievement_tenths: 0,
            opponent_reflect_active: false,
            notes: Vec::new(),
            impacts: Vec::new(),
            stage_damage: [None; 2],
            reflec_flights: Vec::new(),
            reflec_particles: Vec::new(),
            ready_tick: None,
            stage_tick: 0,
            background_change_tick: None,
            background_alpha_percent: 100,
            no_miss: [None; 2],
            wall_reflections: Vec::new(),
            top_assists,
            captions: Vec::new(),
            judge_zones: Vec::new(),
            judge_outlines: Vec::new(),
        }
    }

    #[test]
    fn assist_arrows_light_in_place_across_both_halves() {
        let skin = Skin::builtin();
        for upper in [true, false] {
            let guide = TopAssist::from_countdown(58, 1, upper).unwrap();
            let scene = scene_with(vec![guide]);
            let (line, direction) = if upper {
                (scene.geo.line_opponent, 1.)
            } else {
                (scene.geo.line_local, -1.)
            };
            let mut out = vec![];
            push_lane_guides(&mut out, &scene, false, Some(&skin), NoteClips(None));
            assert_eq!(out.len(), 5);
            for (i, (arrow, level)) in out[1..].iter().zip([28, 84, 140, 196]).enumerate() {
                assert_eq!(
                    arrow.center,
                    [384., line as f32 + direction * (45. + 56. * i as f32)]
                );
                assert_eq!(arrow.color[3], level as f32 / 255.);
                assert_eq!(arrow.flags, 9);
            }
        }
    }

    #[test]
    fn judge_zone_outline_covers_the_reported_pixels() {
        let mut out = Vec::new();
        push_judge_zone(&mut out, [100, 360, 900, 1100], false);
        // Two ticks per corner, and the ticks' extents are the reported rectangle.
        assert_eq!(out.len(), 8);
        assert!(out.iter().all(|instance| instance.color == ZONE_EDGE));
        let bounds = out
            .iter()
            .map(|i| {
                let [cx, cy] = i.center;
                let [hx, hy] = i.half;
                [cx - hx, cx + hx, cy - hy, cy + hy]
            })
            .fold(
                [
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                ],
                |acc, r| {
                    [
                        acc[0].min(r[0]),
                        acc[1].max(r[1]),
                        acc[2].min(r[2]),
                        acc[3].max(r[3]),
                    ]
                },
            );
        assert_eq!(bounds, [100.0, 360.0, 900.0, 1100.0]);
        // The first tick is the top-left corner's horizontal arm.
        assert_eq!(out[0].center, [110.0, 901.0]);
        assert_eq!(out[0].half, [10.0, 1.0]);
    }

    #[test]
    fn judge_zones_are_corner_brackets_at_the_aim_points() {
        // Product extension: at the arcade area scale the centre lane zone is centred on the
        // judgement line and the centre ring zone on the judgement ring.
        let mut out = Vec::new();
        for rect in [[254, 514, 893, 1303], [254, 514, 774, 968]] {
            push_judge_zone(&mut out, rect, false);
        }
        assert_eq!(out.len(), 16, "eight ticks per zone");
        assert_eq!(out[0].center, [264.0, 894.0]);
        assert_eq!(out[0].half, [10.0, 1.0]);
        assert_eq!(out[8].center, [264.0, 775.0]);
    }

    #[test]
    fn judge_zones_are_drawn_only_while_the_overlay_is_on() {
        // Product extension: the overlay switch gates every zone and outline of the scene, lane
        // and TOP alike.
        let mut scene = scene_with(Vec::new());
        scene.judge_zones = [
            SceneJudgeZone {
                upper: false,
                top: false,
                rect: [254, 514, 893, 1303],
            },
            SceneJudgeZone {
                upper: false,
                top: true,
                rect: [254, 514, 774, 968],
            },
        ]
        .to_vec();
        scene.judge_outlines = [
            SceneJudgeOutline {
                long: true,
                rect: [240, 528, 882, 1314],
            },
            SceneJudgeOutline {
                long: false,
                rect: [520, 760, 893, 1303],
            },
        ]
        .to_vec();
        let build = |overlay: bool| {
            let mut out = Vec::new();
            let _ = SceneInstanceBuilder::new().push_scene_instances(
                &mut out,
                &scene,
                false,
                None,
                NoteClips(None),
                VisualStyle {
                    frame_style: 0,
                    object_scale: 1.0,
                    caption_layout: None,
                    multi_fx: MultiFx::Standard,
                    alternate_hits: [false; 2],
                    lane_guide: false,
                    judge_area_overlay: overlay,
                    beam_color: None,
                },
            );
            out
        };
        let on = build(true);
        assert_eq!(
            on.iter()
                .filter(|instance| instance.color == ZONE_EDGE)
                .count(),
            16,
            "eight ticks per zone"
        );
        assert_eq!(
            on.iter()
                .filter(|instance| instance.color == OUTLINE_LONG)
                .count(),
            8,
            "the long outline follows the switch"
        );
        assert_eq!(
            on.iter()
                .filter(|instance| instance.color == OUTLINE_SLIDE)
                .count(),
            8,
            "the slide outline follows the switch"
        );
        let off = build(false);
        assert!(
            off.iter().all(|instance| {
                instance.color != ZONE_EDGE
                    && instance.color != OUTLINE_LONG
                    && instance.color != OUTLINE_SLIDE
            }),
            "switched off draws neither zone nor outline"
        );
    }

    #[test]
    fn judge_outlines_are_corner_brackets() {
        // Product extension: a long note's rectangle, 288 x 432 px at the arcade scale,
        // marked by eight corner ticks (16 px arms, 1.5 px stroke).
        let mut out = Vec::new();
        push_judge_outline(
            &mut out,
            &SceneJudgeOutline {
                long: true,
                rect: [240, 528, 882, 1314],
            },
            false,
        );
        assert_eq!(out.len(), 8);
        assert_eq!(out[0].center, [248.0, 882.75]);
        assert_eq!(out[0].half, [8.0, 0.75]);
        assert!(out.iter().all(|instance| instance.color == OUTLINE_LONG));

        let mut out = Vec::new();
        push_judge_outline(
            &mut out,
            &SceneJudgeOutline {
                long: false,
                rect: [520, 760, 893, 1303],
            },
            false,
        );
        assert_eq!(out.len(), 8);
        assert!(out.iter().all(|instance| instance.color == OUTLINE_SLIDE));
        assert_eq!(out[0].center, [528.0, 893.75]);
    }

    #[test]
    fn assist_fallback_draws_each_active_ring_and_skips_zero_opacity() {
        let scene = scene_with(vec![
            TopAssist::from_countdown(90, 0, false).unwrap(),
            TopAssist::from_countdown(75, 1, false).unwrap(),
            TopAssist::from_countdown(1, 1, true).unwrap(),
        ]);
        let mut out = Vec::new();
        push_lane_guides(&mut out, &scene, false, None, NoteClips(None));
        assert_eq!(
            out.len(),
            20,
            "two columns and six active arrows, each with a stem and two arms"
        );
    }
}
