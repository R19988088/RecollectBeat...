use super::*;
use crate::renderer::ColorSpace;
use crate::renderer::Sprite;

#[test]
fn clear_mask_clips_the_texture_and_keeps_the_outline_fixed() {
    let mut skin = Skin::builtin();
    skin.sprites.insert(
        "cl_gauge".into(),
        Sprite {
            x: 25,
            y: 30,
            w: 840,
            h: 40,
        },
    );
    for (value, width) in [(0, 0.0), (500, 210.0), (1000, 420.0), (500, 210.0)] {
        let mut out = vec![];
        NoteClips(None).clear_gauge(&mut out, Some(&skin), 384., value);
        let outline = out.pop().unwrap();
        assert_eq!(outline.center, [384., 973.]);
        assert_eq!(outline.half, [251., 10.]);
        assert_ne!(outline.flags & 512, 0);
        if width == 0. {
            assert!(out.is_empty());
            continue;
        }
        let fill = out[0];
        assert_eq!(fill.center, [134. + width / 2., 973.]);
        assert_eq!(fill.half, [width / 2., 10.]);
        assert_eq!(fill.flags & 512, 0);
        assert_eq!(fill.uv_max[0], (25. + width * 2.) / skin.atlas_w as f32);
    }
}

#[test]
fn jr_segments_reveal_in_order_for_both_colors() {
    for red in [false, true] {
        let mut out = vec![];
        NoteClips(None).jr_gauge(
            &mut out,
            None,
            150,
            384.,
            947.,
            if red {
                crate::Palette::Red
            } else {
                crate::Palette::Blue
            },
            ColorSpace::Linear,
        );
        let fills: Vec<_> = out.iter().filter(|part| part.flags & 1 != 0).collect();
        assert_eq!(fills.len(), 2);
        assert_eq!(fills[0].center, [135. + 48.5, 947.]);
        assert_eq!(fills[0].half, [48.5, 8.]);
        assert_eq!(fills[1].center, [235. + 26.5, 947.]);
        assert_eq!(fills[1].half, [26.5, 8.]);
        let x = if red { 1. } else { 102. };
        assert_eq!(fills[1].uv_min[0], x / 1024.);
        assert_eq!(fills[1].uv_max[0], (x + 53.) / 1024.);
    }
}

#[test]
fn hud_swing_translates_the_complete_local_gauge() {
    let mut skin = Skin::builtin();
    skin.sprites.insert(
        "cl_gauge".into(),
        Sprite {
            x: 25,
            y: 30,
            w: 840,
            h: 40,
        },
    );
    let mut out = vec![];
    NoteClips(None).clear_gauge(&mut out, Some(&skin), 381.55, 500);
    assert_eq!(out[0].center, [381.55 - 250. + 105., 973.]);
    assert_eq!(out[1].center, [381.55, 973.]);

    out.clear();
    NoteClips(None).jr_gauge(
        &mut out,
        None,
        150,
        381.55,
        947.,
        crate::Palette::Blue,
        ColorSpace::Linear,
    );
    assert!((out[1].center[0] - 181.05).abs() < 1e-4);
    assert!((out[3].center[0] - 259.05).abs() < 1e-4);
}

/// HARD HUD scene: the synthetic chart drives a real stage clock; the life values and
/// the readouts are then pinned to the values the arcade HUD shows.
fn hard_scene() -> Scene {
    use rbviewer_core::scene::{GaugeMode, ScoreReadout};
    let chart = include_str!("../../../../../viewer/tests/fixtures/synthetic.json");
    let options = rbviewer_core::Options {
        gauge_mode: GaugeMode::Hard,
        ..rbviewer_core::Options::default()
    };
    let mut play = rbviewer_core::Playback::from_json(chart, options).unwrap();
    let _ = play.advance_to(play.first_time());
    let mut scene = play.scene();
    scene.gauge_mode = GaugeMode::Hard;
    scene.life = [
        Life {
            current: 150,
            max: 1000,
        },
        Life {
            current: 1000,
            max: 1000,
        },
    ];
    scene.display_gauges = Some([0, 0]);
    scene.score_readouts = [
        Some(ScoreReadout {
            score: 0,
            combo: 0,
            unbroken: false,
        }),
        Some(ScoreReadout {
            score: 0,
            combo: 10,
            unbroken: false,
        }),
    ];
    scene
}

fn hard_skin() -> Skin {
    let mut skin = Skin::builtin();
    for (name, w, h) in [
        ("reflesia_life_gauge_line", 532, 54),
        ("reflesia_life_gauge_you", 240, 18),
        ("reflesia_life_gauge_rival", 240, 18),
        ("reflesia_gauge_base_you", 514, 64),
        ("cl_gauge_base_rival", 514, 36),
        ("life_you_blue", 100, 14),
        ("life_rival_red", 100, 14),
        ("combo_small_white", 70, 14),
    ] {
        skin.sprites
            .insert(name.into(), Sprite { x: 0, y: 0, w, h });
    }
    for name in digits!("combo_small_as_white_") {
        skin.sprites.insert(
            name.into(),
            Sprite {
                x: 0,
                y: 0,
                w: 28,
                h: 36,
            },
        );
    }
    for name in digits!("life_as_red_")
        .into_iter()
        .chain(digits!("life_as_yellow_"))
    {
        skin.sprites.insert(
            name.into(),
            Sprite {
                x: 0,
                y: 0,
                w: 74,
                h: 92,
            },
        );
    }
    skin
}

#[test]
fn hard_hud_places_the_versus_bar_life_digits_and_combo_rows() {
    let scene = hard_scene();
    let skin = hard_skin();
    let mut out = Vec::new();
    NoteClips(None).hard_hud(
        &mut out,
        &scene,
        Some(&skin),
        (true, false),
        crate::OpponentVisibility::Shown,
        384.0,
        384.0,
        ColorSpace::Linear,
    );
    // 0: versus bar frame, 1: rival fill, 2: local fill.
    assert_eq!(out[0].center, [384.0, 615.0]);
    assert_eq!(out[0].half, [266.0, 27.0]);
    let rival = out[1];
    assert_eq!(rival.center, [524.0, 615.0]);
    assert_eq!(rival.half, [120.0, 9.0]);
    let local = out[2];
    // 15% of the 240 px strip, anchored on the centre end.
    assert_eq!(local.center, [346.0, 615.0]);
    assert_eq!(local.half, [18.0, 9.0]);
    assert!(
        local.uv_min[0] > local.uv_max[0] - 0.05,
        "the local fill shows the right end of the gradient"
    );
    assert_eq!(rival.uv_min[0], 0.0);
    // The two JR panels and the HP labels.
    let has = |center: [f32; 2], half: [f32; 2]| {
        out.iter()
            .any(|part| part.center == center && part.half == half)
    };
    assert!(has([384.0, 360.0], [257.0, 18.0]), "rival JR panel");
    assert!(has([384.0, 956.0], [257.0, 32.0]), "local JR panel");
    assert!(has([384.0, 651.0], [50.0, 7.0]), "YOUR HP label");
    assert!(has([384.0, 580.0], [50.0, 7.0]), "RIVAL HP label");
    // Digits: 15 at 74 px cells right of centre, 100 for the rival.
    let digits = |y: f32| {
        out.iter()
            .filter(|part| part.center[1] == y && part.half[0] == 37.0)
            .map(|part| part.center[0])
            .collect::<Vec<_>>()
    };
    assert_eq!(digits(711.0), [421.0, 347.0]);
    assert_eq!(digits(518.0), [458.0, 384.0, 310.0]);
    // Rival combo 10 at (398, 370); the local combo has no digits at 0.
    assert!(has([398.0, 300.0], [14.0, 18.0]));
    assert!(has([370.0, 300.0], [14.0, 18.0]));
    assert!(!out
        .iter()
        .any(|part| part.center[1] == 783.0 && part.half[0] == 14.0));
    // Combo labels stay visible even at combo 0.
    assert!(has([384.0, 815.0], [35.0, 7.0]));
    assert!(has([384.0, 269.0], [35.0, 7.0]));
}

#[test]
fn hard_hud_draws_the_builtin_bar_digits_and_labels_without_arcade_art() {
    let scene = hard_scene();
    let skin = Skin::builtin();
    assert!(skin
        .role_or("reflesia_life_gauge_line", "reflesia_life_gauge_line")
        .is_none());
    let mut out = Vec::new();
    NoteClips(None).hard_hud(
        &mut out,
        &scene,
        Some(&skin),
        (true, false),
        crate::OpponentVisibility::Shown,
        384.0,
        384.0,
        ColorSpace::Linear,
    );
    // Frame trough, then the clipped local fill (15% of 240 px at the centre end).
    assert!(out
        .iter()
        .any(|part| part.center == [384.0, 615.0] && part.half == [266.0, 10.0]));
    assert!(out
        .iter()
        .any(|part| { part.center == [346.0, 615.0] && (part.half[0] - 18.0).abs() < 1e-4 }));
    // The shared digit sheet provides 74x92 HP cells and 100x14 labels.
    assert!(out
        .iter()
        .any(|part| part.center == [421.0, 711.0] && part.half == [37.0, 46.0]));
    assert!(out
        .iter()
        .any(|part| part.center == [384.0, 580.0] && part.half == [50.0, 7.0]));
    assert!(out
        .iter()
        .any(|part| part.center == [384.0, 651.0] && part.half == [50.0, 7.0]));
}

#[test]
fn the_builtin_danger_effect_washes_the_field_and_both_bands() {
    let mut out = Vec::new();
    NoteClips(None).danger_wash(&mut out, 1.0, ColorSpace::Linear);
    assert_eq!(out.len(), 3);
    assert_eq!(out[0].center, [384.0, 680.0]);
    assert_eq!(out[0].half, [384.0, 680.0]);
    assert!((out[0].color[3] - 0.05).abs() < 1e-6);
    for (band, part) in [126.0, 1176.0].into_iter().zip(&out[1..]) {
        assert_eq!(part.center, [384.0, band]);
        assert_eq!(part.half, [384.0, 32.0]);
        assert!((part.color[3] - 0.18).abs() < 1e-6);
    }
    out.clear();
    NoteClips(None).danger_wash(&mut out, 0.0, ColorSpace::Linear);
    assert!(out.is_empty(), "no wash while the layer is hidden");
}

#[test]
fn the_failed_shutter_holds_its_closed_pose() {
    let mut out = Vec::new();
    NoteClips(None).failed_shutter(&mut out, 200, ColorSpace::Linear);
    assert_eq!(out.len(), 2, "two builtin panels cover the field");
    assert_eq!(out[0].center, [192.0, 680.0]);
    assert_eq!(out[1].center, [576.0, 680.0]);
    for panel in &out {
        assert_eq!(panel.half, [192.0, 680.0], "each panel covers one half");
    }
}

#[test]
fn hard_hud_tints_yellow_digits_when_the_red_family_is_missing() {
    let scene = hard_scene();
    let mut skin = hard_skin();
    for name in digits!("life_as_red_") {
        skin.sprites.remove(name);
    }
    let mut out = Vec::new();
    NoteClips(None).hard_hud(
        &mut out,
        &scene,
        Some(&skin),
        (true, false),
        crate::OpponentVisibility::Hidden,
        384.0,
        384.0,
        ColorSpace::Linear,
    );
    let low_digit = out
        .iter()
        .find(|part| part.center == [421.0, 711.0])
        .expect("low life digit");
    assert!(low_digit.color[1] < 0.5, "the fallback tints yellow red");
    // The rival stays yellow without a tint.
    let rival_digit = out
        .iter()
        .find(|part| part.center == [458.0, 518.0])
        .expect("rival digit");
    assert_eq!(rival_digit.color, [1.0, 1.0, 1.0, 1.0]);
}
