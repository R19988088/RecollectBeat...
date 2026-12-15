//! Normal-mode HUD placements from gmbase_00 / cl_gauge_you.
use super::lettering::{glyph, Glyph};
use super::note_animation::NoteClips;
use super::primitives::{push_rect, push_sprite};
use super::skin::{resolve_role, resolve_role_or, HotRole};
use super::{Instance, Skin, Sprite};
use crate::animation::Role;
use rbviewer_core::scene::Life;
use rbviewer_core::Scene;
use rustc_hash::FxHashMap;

macro_rules! digits {
    ($prefix:literal) => {
        [
            concat!($prefix, "00"),
            concat!($prefix, "01"),
            concat!($prefix, "02"),
            concat!($prefix, "03"),
            concat!($prefix, "04"),
            concat!($prefix, "05"),
            concat!($prefix, "06"),
            concat!($prefix, "07"),
            concat!($prefix, "08"),
            concat!($prefix, "09"),
        ]
    };
}

const COUNT_LABELS: [&str; 5] = [
    "cl_gauge_judge_just",
    "cl_gauge_judge_great",
    "cl_gauge_judge_good",
    "cl_gauge_judge_keep",
    "cl_gauge_judge_miss",
];
const COUNT_DIGITS: [&str; 10] = digits!("cl_gauge_judge_as_");
const ARS_DIGITS: [&str; 10] = digits!("cl_gauge_ars_as_white_");
const AR_DIGITS: [&str; 10] = digits!("cl_gauge_ar_as_white_");
const LIFE_RED: [&str; 10] = digits!("life_as_red_");
const LIFE_YELLOW: [&str; 10] = digits!("life_as_yellow_");
const COMBO_WHITE: [&str; 10] = digits!("combo_small_as_white_");
const COMBO_YELLOW: [&str; 10] = digits!("combo_small_as_yellow_");
const LIFE_SIDE_LABELS: [&str; 4] = [
    "life_you_red",
    "life_you_blue",
    "life_rival_red",
    "life_rival_blue",
];
const COMBO_LABELS: [&str; 2] = ["combo_small_white", "combo_small_yellow"];
const CLEAR_FILL: Glyph = glyph(HotRole::GlyphClGauge, 1, 386, 420, 20);
const CLEAR_OUTLINE: Glyph = glyph(HotRole::GlyphClGaugeLine, 426, 386, 502, 20);
const JR_RED: Glyph = glyph(HotRole::GlyphJrRed, 1, 411, 98, 16);
const JR_BLUE: Glyph = glyph(HotRole::GlyphJrBlue, 102, 411, 98, 16);

pub(super) struct HotHud {
    pub(super) base_you: Option<Sprite>,
    pub(super) base_rival: Option<Sprite>,
    pub(super) hard_base_you: Option<Sprite>,
    pub(super) life_line: Option<Sprite>,
    pub(super) life_you: Option<Sprite>,
    pub(super) life_rival: Option<Sprite>,
    pub(super) life_side_labels: [Option<Sprite>; 4],
    pub(super) life_labels: Option<Sprite>,
    pub(super) life_digits: [[Option<Sprite>; 10]; 2],
    pub(super) combo_digits: [[Option<Sprite>; 10]; 2],
    pub(super) combo_labels: [Option<Sprite>; 2],
    pub(super) count_labels: [Option<Sprite>; 5],
    pub(super) count_digits: [Option<Sprite>; 10],
    pub(super) ars_digits: [Option<Sprite>; 10],
    pub(super) ar_digits: [Option<Sprite>; 10],
    pub(super) ar_per_white: Option<Sprite>,
    pub(super) judge_ar: Option<Sprite>,
    pub(super) danger_font: Option<Sprite>,
    pub(super) hud_digits: Option<Sprite>,
    pub(super) counter_row: bool,
}

pub(super) fn build_hot(
    roles: &FxHashMap<String, Sprite>,
    sprites: &FxHashMap<String, Sprite>,
) -> HotHud {
    let count_labels = std::array::from_fn(|i| resolve_role_or(roles, sprites, COUNT_LABELS[i]));
    let count_digits = std::array::from_fn(|i| resolve_role_or(roles, sprites, COUNT_DIGITS[i]));
    let counter_row =
        count_labels.iter().all(Option::is_some) && count_digits.iter().all(Option::is_some);
    HotHud {
        base_you: resolve_role_or(roles, sprites, "cl_gauge_base_you"),
        base_rival: resolve_role_or(roles, sprites, "cl_gauge_base_rival"),
        hard_base_you: resolve_role_or(roles, sprites, "reflesia_gauge_base_you"),
        life_line: resolve_role_or(roles, sprites, "reflesia_life_gauge_line"),
        life_you: resolve_role_or(roles, sprites, "reflesia_life_gauge_you"),
        life_rival: resolve_role_or(roles, sprites, "reflesia_life_gauge_rival"),
        life_side_labels: std::array::from_fn(|i| {
            resolve_role_or(roles, sprites, LIFE_SIDE_LABELS[i])
        }),
        life_labels: resolve_role(roles, "life_labels"),
        life_digits: [
            std::array::from_fn(|i| resolve_role_or(roles, sprites, LIFE_RED[i])),
            std::array::from_fn(|i| resolve_role_or(roles, sprites, LIFE_YELLOW[i])),
        ],
        combo_digits: [
            std::array::from_fn(|i| resolve_role_or(roles, sprites, COMBO_WHITE[i])),
            std::array::from_fn(|i| resolve_role_or(roles, sprites, COMBO_YELLOW[i])),
        ],
        combo_labels: std::array::from_fn(|i| resolve_role_or(roles, sprites, COMBO_LABELS[i])),
        count_labels,
        count_digits,
        ars_digits: std::array::from_fn(|i| resolve_role_or(roles, sprites, ARS_DIGITS[i])),
        ar_digits: std::array::from_fn(|i| resolve_role_or(roles, sprites, AR_DIGITS[i])),
        ar_per_white: resolve_role_or(roles, sprites, "cl_gauge_ar_per_white"),
        judge_ar: resolve_role_or(roles, sprites, "cl_gauge_judge_ar"),
        danger_font: resolve_role_or(roles, sprites, "danger_font"),
        hud_digits: resolve_role(roles, "hud_digits"),
        counter_row,
    }
}

/// Reveal the left portion of the image at its native scale.
fn draw_fill(
    out: &mut Vec<Instance>,
    skin: Option<&Skin>,
    art: &Glyph,
    left: f32,
    y: f32,
    width: f32,
) {
    if width <= 0.0 {
        return;
    }
    art.draw(
        out,
        skin,
        [left + width * 0.5, y],
        [1.0; 2],
        191,
        false,
        true,
    );
    let Some(fill) = out.last_mut() else {
        return;
    };
    let fraction = width / (2.0 * fill.half[0]);
    fill.uv_max[0] = fill.uv_min[0] + (fill.uv_max[0] - fill.uv_min[0]) * fraction;
    fill.half[0] = width * 0.5;
}

#[allow(
    clippy::too_many_arguments,
    reason = "Gauge sprite placement retains independent layout and atlas inputs."
)]
fn draw_sprite(
    out: &mut Vec<Instance>,
    skin: Option<&Skin>,
    sprite: Option<&Sprite>,
    x: f32,
    y: f32,
    alpha: f32,
    srgb: super::ColorSpace,
) -> bool {
    let (Some(skin), Some(sprite)) = (skin, sprite) else {
        return false;
    };
    push_sprite(
        out,
        x,
        y,
        sprite.w as f32,
        sprite.h as f32,
        sprite,
        skin.atlas_w,
        skin.atlas_h,
        [1.0, 1.0, 1.0, alpha],
        srgb,
    );
    true
}

pub(super) fn has_counter_row(skin: &Skin) -> bool {
    skin.hud().counter_row
}

impl NoteClips<'_> {
    #[allow(
        clippy::too_many_arguments,
        reason = "Gauge rendering keeps scene, palette, and layout inputs explicit."
    )]
    pub fn gauges(
        self,
        out: &mut Vec<Instance>,
        scene: &Scene,
        skin: Option<&Skin>,
        colors: (bool, bool),
        show_rival: crate::OpponentVisibility,
        hud_x: f32,
        srgb: super::ColorSpace,
    ) {
        let Some(charge) = scene.display_gauges else {
            return;
        };
        let hud = skin.map(Skin::hud);
        if let Some(hud) = hud {
            draw_sprite(out, skin, hud.base_you.as_ref(), hud_x, 968.0, 1.0, srgb);
        }
        self.jr_gauge(
            out,
            skin,
            charge[0],
            hud_x,
            947.0,
            if colors.1 {
                crate::Palette::Red
            } else {
                crate::Palette::Blue
            },
            srgb,
        );
        self.clear_gauge(out, skin, hud_x, scene.clear_display);
        if show_rival.is_shown() {
            let y = scene.geo.line_opponent as f32 + 156.0;
            if let Some(hud) = hud {
                draw_sprite(out, skin, hud.base_rival.as_ref(), hud_x, y, 1.0, srgb);
            }
            self.jr_gauge(
                out,
                skin,
                charge[1],
                hud_x,
                y - 6.0,
                if colors.0 {
                    crate::Palette::Red
                } else {
                    crate::Palette::Blue
                },
                srgb,
            );
        }
        if let Some(hud) = hud.filter(|hud| hud.counter_row) {
            let anchors = [
                (439, 74, 491),
                (337, 73, 391),
                (237, 73, 290),
                (136, 73, 190),
                (37, 73, 89),
            ];
            for ((label, (x, y, right)), mut value) in
                hud.count_labels.iter().zip(anchors).zip(scene.judge_counts)
            {
                let alpha = if value == 0 { 0.5 } else { 1.0 };
                draw_sprite(
                    out,
                    skin,
                    label.as_ref(),
                    hud_x - 257.0 + x as f32,
                    (924 + y) as f32,
                    alpha,
                    srgb,
                );
                for digit in 0..4 {
                    draw_sprite(
                        out,
                        skin,
                        hud.count_digits[(value % 10) as usize].as_ref(),
                        hud_x - 257.0 + (right - 9 * digit) as f32,
                        996.0,
                        alpha,
                        srgb,
                    );
                    value /= 10;
                }
            }
            let mut rate = scene.achievement_tenths;
            for (i, (x, y)) in [(484, 51), (468, 49), (456, 49), (446, 49)]
                .into_iter()
                .enumerate()
            {
                if i > 1 && rate == 0 {
                    break;
                }
                let table = if i == 0 {
                    &hud.ars_digits
                } else {
                    &hud.ar_digits
                };
                draw_sprite(
                    out,
                    skin,
                    table[(rate % 10) as usize].as_ref(),
                    hud_x - 257.0 + x as f32,
                    (924 + y) as f32,
                    1.0,
                    srgb,
                );
                rate /= 10;
            }
            draw_sprite(
                out,
                skin,
                hud.ar_per_white.as_ref(),
                hud_x + 230.0,
                975.0,
                1.0,
                srgb,
            );
        }
    }

    /// Failed-play shutter (`gmparts/shutter`, 120 frames). The authored movie slides the
    /// two `failed_base_*` wooden panels over the field; a skin without it closes two plain
    /// panels over the first 60 frames.
    pub fn failed_shutter(self, out: &mut Vec<Instance>, tick: i32, srgb: super::ColorSpace) {
        // The authored 120-frame movie ends closed; its FrameTrack loops, which would
        // reopen the field. Hold the last authored pose like the arcade does.
        let tick = tick.clamp(0, 118);
        if self.sprite(
            out,
            Role::FailedShutter,
            (384.0, 680.0),
            tick,
            1.0,
            0.0,
            1.0,
        ) {
            return;
        }
        let closed = (tick as f32 / 60.0).clamp(0.0, 1.0);
        let width = 384.0 * closed;
        if width <= 0.0 {
            return;
        }
        push_rect(
            out,
            width * 0.5,
            680.0,
            width,
            1360.0,
            0.0,
            [0.16, 0.10, 0.05, 1.0],
            srgb,
        );
        push_rect(
            out,
            768.0 - width * 0.5,
            680.0,
            width,
            1360.0,
            0.0,
            [0.16, 0.10, 0.05, 1.0],
            srgb,
        );
    }

    /// Builtin `danger_eff` stand-in: a red wash and the two band highlights. Used only
    /// when the skin has no `danger_eff` movie; the authored layer provides its own pulse.
    pub fn danger_wash(self, out: &mut Vec<Instance>, alpha: f32, srgb: super::ColorSpace) {
        if alpha <= 0.0 {
            return;
        }
        push_rect(
            out,
            384.0,
            680.0,
            768.0,
            1360.0,
            0.0,
            [0.55, 0.06, 0.04, 0.05 * alpha],
            srgb,
        );
        for band in [126.0, 1176.0] {
            push_rect(
                out,
                384.0,
                band,
                768.0,
                64.0,
                0.0,
                [0.9, 0.1, 0.06, 0.18 * alpha],
                srgb,
            );
        }
    }

    /// Builtin DANGER bands, used when the skin has no `gmparts/danger` movie.
    ///
    /// The authored scene scrolls one 304x52 `danger_font` cutout from x=780 to
    /// x=471.2 over 60 frames (5.234 px per step) on the two bands at y=126/1176.
    pub fn danger_bands(
        self,
        out: &mut Vec<Instance>,
        skin: Option<&Skin>,
        tick: i32,
        alpha: f32,
        srgb: super::ColorSpace,
    ) {
        let Some((sk, sprite)) = skin.and_then(|sk| Some((sk, sk.hud().danger_font.as_ref()?)))
        else {
            return;
        };
        let x0 = 780.0 - 5.2343 * tick.max(0) as f32;
        for band in [126.0, 1176.0] {
            let mut x = x0 - 304.0 * 3.0;
            while x < 768.0 + 152.0 {
                push_sprite(
                    out,
                    x,
                    band,
                    sprite.w as f32,
                    sprite.h as f32,
                    sprite,
                    sk.atlas_w,
                    sk.atlas_h,
                    [1.0, 1.0, 1.0, alpha],
                    srgb,
                );
                x += 304.0;
            }
        }
    }

    /// Normal-mode bar on the cl_gauge anchor of cl_gauge_you.
    /// Normal-mode bar on the cl_gauge anchor of cl_gauge_you.
    fn clear_gauge(self, out: &mut Vec<Instance>, skin: Option<&Skin>, center_x: f32, value: i32) {
        let fraction = value as f32 / 1000.0;
        if let Some(layer) = self.layer(Role::ClearGauge) {
            let tick = (f64::from(fraction) * (layer.duration() - 1) as f64) as i32;
            self.sprite(
                out,
                Role::ClearGauge,
                (center_x, 973.0),
                tick,
                1.0,
                0.0,
                0.75,
            );
        } else {
            // The 502px canvas has a 420px moving mask. Authored placements
            // are quantized to twentieths of a pixel on these seven frames.
            let tick = (f64::from(fraction) * 420.0) as i32;
            let offset = match tick {
                241 | 243 | 245 | 248 | 250 | 252 | 254 => -0.05,
                _ => 0.0,
            };
            let width = tick as f32
                + if matches!(tick, 241 | 243 | 245) {
                    0.05
                } else {
                    0.0
                };
            draw_fill(
                out,
                skin,
                &CLEAR_FILL,
                center_x - 250.0 + offset,
                973.0,
                width,
            );
            CLEAR_OUTLINE.draw(out, skin, [center_x, 973.0], [1.0; 2], 191, false, true);
        }
    }

    /// : five independently frame-selected segments, each with a 100-point target.
    #[allow(
        clippy::too_many_arguments,
        reason = "Gauge rendering keeps independent layout and palette inputs explicit."
    )]
    fn jr_gauge(
        self,
        out: &mut Vec<Instance>,
        skin: Option<&Skin>,
        charge: i32,
        center_x: f32,
        y: f32,
        red: crate::Palette,
        srgb: super::ColorSpace,
    ) {
        let red = red.is_red();
        let role = if red { Role::GaugeRed } else { Role::GaugeBlue };
        for i in 0..5 {
            let x = center_x - 200.0 + 100.0 * i as f32;
            let value = (charge - 100 * i).clamp(0, 100);
            push_rect(out, x, y, 98.0, 16.0, 0.0, [0.12, 0.10, 0.15, 0.62], srgb);
            // selects trunc(106 * ratio) in the authored clip.
            let tick = ((value as f32 / 100.0) as f64 * 106.0) as i32;
            if let Some(layer) = self.layer(role) {
                let tick = tick.min(layer.duration() as i32 - 1);
                self.sprite(out, role, (x, y), tick, 1.0, 0.0, 0.75);
            } else {
                let tick = tick.min(97);
                let offset = match tick {
                    48 => 0.05,
                    62 | 63 => -0.05,
                    _ => 0.0,
                };
                let art = if red { &JR_RED } else { &JR_BLUE };
                draw_fill(out, skin, art, x - 49.0 + offset, y, tick as f32);
            }
        }
    }
}

mod hard;

#[cfg(test)]
mod tests;
