//! Background and judgement-line instance construction.

use rbviewer_core::layout::{BORDER_BOTTOM, BORDER_TOP, BORDER_X, HIT_ZONE_INSET, PLAY_H, PLAY_W};
use rbviewer_core::SceneGeo;

use super::primitives::{push_rect, push_rotated_rect, push_sprite};
use super::skin::HotRole;
use super::{ColorSpace, Instance, Skin};

///, /. Both sides share the clock-driven band
/// opacity. The thin foreground is drawn over it at full strength.
pub(super) fn draw_judge_line(
    out: &mut Vec<Instance>,
    skin: Option<&Skin>,
    y: f32,
    red: crate::Palette,
    [line, glow]: [f32; 2],
    surface_srgb: ColorSpace,
) {
    // Historical atlas names: local is pink, opponent is blue.
    let (band, centre, rgb) = if red.is_red() {
        (
            HotRole::JudgeBgLocal,
            HotRole::JudgeLineLocal,
            [1.0, 0.35, 0.56],
        )
    } else {
        (
            HotRole::JudgeBgOpponent,
            HotRole::JudgeLineOpponent,
            [0.40, 0.70, 1.0],
        )
    };
    let [r, g, b] = rgb;
    // : D3D9 saturates the vertex colour before applying the texture alpha.
    // During a pre-roll slowdown the line layer itself can exceed 100 percent.
    let glow = glow.min(1.0);
    // Both native layers span 798 pixels about x=384; the viewport crops the ends.
    let width = 798.0;
    let x = PLAY_W / 2.0;
    for (role, alpha, additive) in [(band, glow, true), (centre, line, false)] {
        let start = out.len();
        if let Some((sk, part)) = skin.and_then(|sk| Some((sk, sk.hot(role)?))) {
            push_sprite(
                out,
                x,
                y,
                part.w as f32,
                part.h as f32,
                part,
                sk.atlas_w,
                sk.atlas_h,
                [1.0, 1.0, 1.0, alpha],
                surface_srgb,
            );
            // : all four native line layers keep the texture's point filter.
            if let Some(sprite) = out.get_mut(start) {
                sprite.flags |= 32;
            }
        } else if additive {
            // The outside rims of the 72 px band brighten towards the edge.
            for (offset, rotation) in [(-27.0, std::f32::consts::PI), (27.0, 0.0)] {
                push_rotated_rect(
                    out,
                    x,
                    y + offset,
                    width,
                    18.0,
                    0.0,
                    [r, g, b, glow * 0.48],
                    surface_srgb,
                    rotation,
                );
                if let Some(instance) = out.last_mut() {
                    instance.flags = 2;
                }
            }
        } else {
            push_rect(out, x, y, width, 12.0, 0.0, [r, g, b, line], surface_srgb);
            push_rect(
                out,
                x,
                y,
                width,
                2.0,
                0.0,
                [1.0, 1.0, 1.0, line],
                surface_srgb,
            );
        }
        // selects blend 1 for the background, mapped to AFP 8.
        if additive {
            for instance in &mut out[start..] {
                instance.flags |= 8;
            }
        }
    }
}

/// Procedural playfield decor: lane dividers, the outer border, the hit-zone tint and the
/// entry lines. The base panel is not decor — hiding it would leave a hole.
pub(super) fn build_background(
    out: &mut Vec<Instance>,
    show_opponent: crate::OpponentVisibility,
    geo: SceneGeo,
    surface_srgb: ColorSpace,
    skin_enabled: crate::FeatureState,
    decor: crate::FeatureState,
    skin: Option<&Skin>,
    clear: bool,
) {
    // ReflecBeatNext official stage backdrop (atlas role `bg_playfield`, 720x1024): it is a
    // complete field painting, so the flat panel and the procedural lane decor are skipped.
    // Past the 70% gauge threshold the stage switches to `gm_bg_classic_clear` and adds the
    // translucent golden `gm_bg_clear_eff` glow on top.
    let backdrop = if clear { "bg_playfield_clear" } else { "bg_playfield" };
    if let Some((sk, part)) = skin.and_then(|sk| {
        let role = sk
            .role(backdrop)
            .or_else(|| sk.role("bg_playfield"))?;
        Some((sk, role))
    }) {
        push_sprite(
            out,
            PLAY_W / 2.0,
            PLAY_H / 2.0,
            part.w as f32,
            part.h as f32,
            part,
            sk.atlas_w,
            sk.atlas_h,
            [1.0, 1.0, 1.0, 1.0],
            surface_srgb,
        );
        if clear {
            if let Some((_, eff)) = skin.and_then(|sk| Some((sk, sk.role("bg_clear_eff")?))) {
                let start = out.len();
                push_sprite(
                    out,
                    PLAY_W / 2.0,
                    PLAY_H / 2.0,
                    eff.w as f32,
                    eff.h as f32,
                    eff,
                    sk.atlas_w,
                    sk.atlas_h,
                    [1.0, 1.0, 1.0, 1.0],
                    surface_srgb,
                );
                if let Some(instance) = out.get_mut(start) {
                    instance.flags |= 8;
                }
            }
        }
        return;
    }
    // Every gameplay line comes from the scene's HI-SPEED geometry: the in-field lines are the
    // fixed arcade constants at every factor, only the entry bands recede with the speed.
    let line_local = geo.line_local as f32;
    let entry_local = geo.entry_local as f32;
    let entry_opponent = geo.entry_opponent as f32;
    let hit_zone_top = line_local - HIT_ZONE_INSET;
    let panel = [0.065, 0.075, 0.105, 1.0];
    push_rect(
        out,
        PLAY_W / 2.0,
        PLAY_H / 2.0,
        PLAY_W,
        PLAY_H,
        0.0,
        panel,
        surface_srgb,
    );

    if decor.is_enabled() {
        // Lane guides: seven 96 px lanes from x=96 to x=672.
        for k in 0..=7 {
            let x = 96.0 + 96.0 * k as f32;
            push_rect(
                out,
                x,
                (BORDER_TOP + BORDER_BOTTOM) / 2.0,
                1.5,
                BORDER_BOTTOM - BORDER_TOP,
                0.0,
                [0.35, 0.42, 0.55, 0.16],
                surface_srgb,
            );
        }
        // Outer border.
        for (x, y, w, h) in [
            (PLAY_W / 2.0, BORDER_TOP, PLAY_W - 2.0 * BORDER_X, 2.0),
            (PLAY_W / 2.0, BORDER_BOTTOM, PLAY_W - 2.0 * BORDER_X, 2.0),
            (BORDER_X, PLAY_H / 2.0, 2.0, BORDER_BOTTOM - BORDER_TOP),
            (
                PLAY_W - BORDER_X,
                PLAY_H / 2.0,
                2.0,
                BORDER_BOTTOM - BORDER_TOP,
            ),
        ] {
            push_rect(out, x, y, w, h, 0.0, [0.45, 0.52, 0.66, 0.38], surface_srgb);
        }
    }

    if decor.is_enabled() && !skin_enabled.is_enabled() {
        push_rect(
            out,
            PLAY_W / 2.0,
            (hit_zone_top + line_local) / 2.0,
            PLAY_W - 2.0 * BORDER_X,
            line_local - hit_zone_top,
            0.0,
            [0.98, 0.35, 0.56, 0.045],
            surface_srgb,
        );
    }

    if decor.is_enabled() {
        push_rect(
            out,
            PLAY_W / 2.0,
            entry_local,
            PLAY_W - 2.0 * BORDER_X,
            1.0,
            0.0,
            [0.55, 0.62, 0.78, 0.12],
            surface_srgb,
        );
    }
    if decor.is_enabled() && show_opponent.is_shown() {
        push_rect(
            out,
            PLAY_W / 2.0,
            entry_opponent,
            PLAY_W - 2.0 * BORDER_X,
            1.0,
            0.0,
            [0.55, 0.62, 0.78, 0.10],
            surface_srgb,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::Sprite;
    use crate::Palette;

    #[test]
    fn partial_atlas_keeps_both_judge_line_layers() {
        // Only the red centre and the blue band are supplied by the skin.
        let red = Sprite {
            x: 0,
            y: 0,
            w: 16,
            h: 8,
        };
        let blue = Sprite {
            x: 0,
            y: 0,
            w: 16,
            h: 8,
        };
        let skin = Skin {
            score_panel: Default::default(),
            has_counter_row: false,
            atlas_w: 16,
            atlas_h: 8,
            sprites: [("red", red), ("blue", blue)]
                .map(|(name, sprite)| (name.into(), sprite))
                .into_iter()
                .collect(),
            roles: [
                ("judge_line_local".into(), red),
                ("judge_bg_opponent".into(), blue),
            ]
            .into_iter()
            .collect(),
            hot: Default::default(),
        };
        for glow in [1.0, 0.3] {
            let mut red = Vec::new();
            draw_judge_line(
                &mut red,
                Some(&skin),
                500.0,
                Palette::Red,
                [1.0, glow],
                ColorSpace::Linear,
            );
            assert_eq!(red.len(), 3);
            assert_eq!([red[0].center[1], red[1].center[1]], [473.0, 527.0]);
            assert_eq!([red[0].half, red[1].half], [[399.0, 9.0]; 2]);
            assert_eq!([red[0].color[3], red[1].color[3]], [glow * 0.48; 2]);
            assert_eq!((red[2].flags, red[2].color[3]), (1 | 32, 1.0));

            let mut blue = Vec::new();
            draw_judge_line(
                &mut blue,
                Some(&skin),
                200.0,
                Palette::Blue,
                [1.0, glow],
                ColorSpace::Linear,
            );
            assert_eq!(blue.len(), 3);
            assert_eq!((blue[0].flags, blue[0].color[3]), (1 | 8 | 32, glow));
            assert_eq!((blue[1].flags, blue[1].center[1]), (0, 200.0));
        }
    }

    #[test]
    fn clear_threshold_swaps_the_official_backdrop_and_adds_the_glow() {
        let rect = |y: u32| Sprite {
            x: 0,
            y,
            w: 720,
            h: 1024,
        };
        let skin = Skin {
            score_panel: Default::default(),
            has_counter_row: false,
            atlas_w: 1024,
            atlas_h: 4096,
            sprites: Default::default(),
            roles: [
                ("bg_playfield".into(), rect(0)),
                ("bg_playfield_clear".into(), rect(1024)),
                ("bg_clear_eff".into(), rect(2048)),
            ]
            .into_iter()
            .collect(),
            hot: Default::default(),
        };
        let build = |clear: bool| {
            let mut out = vec![];
            build_background(
                &mut out,
                crate::OpponentVisibility::Hidden,
                SceneGeo::default(),
                ColorSpace::Linear,
                crate::FeatureState::Enabled,
                crate::FeatureState::Enabled,
                Some(&skin),
                clear,
            );
            out
        };
        let plain = build(false);
        assert_eq!(plain.len(), 1);
        let clear = build(true);
        assert_eq!(clear.len(), 2);
        assert_ne!(clear[0].uv_min, plain[0].uv_min);
        assert_eq!(clear[0].flags & 8, 0);
        assert_eq!(clear[1].flags & 8, 8);
        assert_ne!(clear[1].uv_min, clear[0].uv_min);
    }
}
