//! Skin atlas data and role lookup.
//!
//! The atlas pixels remain owned by wgpu. This module owns only the validated manifest model and
//! the role-to-sprite lookup used by background and note drawing.

use std::sync::OnceLock;

use rustc_hash::FxHashMap;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub(super) struct Sprite {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) w: u32,
    pub(super) h: u32,
}

impl Sprite {
    /// Row-major animation cells within one packed atlas sprite.
    pub(super) fn cell(&self, index: u32, columns: u32, rows: u32) -> Option<Self> {
        let w = self.w / columns;
        let h = self.h / rows;
        (w > 0 && h > 0 && index / columns < rows).then(|| Self {
            x: self.x + (index % columns) * w,
            y: self.y + (index / columns) * h,
            w,
            h,
        })
    }
}

#[derive(Debug, Deserialize)]
pub(super) struct AtlasSize {
    pub(super) width: u32,
    pub(super) height: u32,
}

#[derive(Debug, Deserialize)]
pub(super) struct SkinManifest {
    pub(super) atlas: AtlasSize,
    pub(super) sprites: FxHashMap<String, Sprite>,
    #[serde(default)]
    pub(super) roles: FxHashMap<String, String>,
}

pub(super) struct Skin {
    pub(super) sprites: FxHashMap<String, Sprite>,
    pub(super) roles: FxHashMap<String, Sprite>,
    pub(super) has_counter_row: bool,
    pub(super) score_panel: super::score::ScorePanel,
    pub(super) atlas_w: u32,
    pub(super) atlas_h: u32,
    pub(super) hot: OnceLock<HotSprites>,
}

impl Skin {
    #[cfg(test)]
    pub(super) fn builtin() -> Self {
        let manifest: SkinManifest =
            serde_json::from_str(include_str!("../../../../assets/skin/atlas.json")).unwrap();
        let roles = resolve_roles(manifest.roles, &manifest.sprites);
        Self {
            sprites: manifest.sprites,
            roles,
            atlas_w: manifest.atlas.width,
            atlas_h: manifest.atlas.height,
            has_counter_row: false,
            score_panel: Default::default(),
            hot: Default::default(),
        }
    }

    pub(super) fn role(&self, role: &str) -> Option<&Sprite> {
        self.roles.get(role)
    }

    pub(super) fn role_or(&self, role: &str, fallback_name: &str) -> Option<&Sprite> {
        self.role(role).or_else(|| self.sprites.get(fallback_name))
    }

    /// Fixed role resolution captured once from the manifest so per-note draws do not hash names.
    pub(super) fn hot(&self, role: HotRole) -> Option<&Sprite> {
        self.hot_table().get(role)
    }

    pub(super) fn hot_uv(&self, role: HotRole) -> Option<(&Sprite, [f32; 4])> {
        self.hot_table().get_uv(role)
    }

    pub(super) fn slide_spark_uv(&self, pose: usize) -> Option<(&Sprite, [f32; 4])> {
        self.hot_table()
            .slide_sparks
            .get(pose)
            .and_then(|hot| hot.as_ref().map(|hot| (&hot.sprite, hot.uv)))
    }

    pub(super) fn hud(&self) -> &super::gauges::HotHud {
        &self.hot_table().hud
    }

    pub(super) fn reflec(&self) -> &super::reflec::HotReflec {
        &self.hot_table().reflec
    }

    pub(super) fn finish_burst(&self) -> &super::finish_burst::HotFinishBurst {
        &self.hot_table().finish_burst
    }

    pub(super) fn ready_letters(&self) -> Option<&[Sprite; 6]> {
        self.hot_table().ready.as_ref()
    }

    pub(super) fn warm_hot(&self) {
        let _ = self.hot_table();
    }

    fn hot_table(&self) -> &HotSprites {
        self.hot.get_or_init(|| {
            HotSprites::build(&self.roles, &self.sprites, self.atlas_w, self.atlas_h)
        })
    }

    #[cfg(test)]
    pub(super) fn invalidate_hot(&mut self) {
        self.hot.take();
    }
}

macro_rules! define_hot_roles {
    (
        fallback: { $($fv:ident => ($frole:literal, $fallback:literal),)* }
        same: { $($sv:ident => $srole:literal,)* }
        role_only: { $($ov:ident => $orole:literal,)* }
    ) => {
        #[derive(Clone, Copy, Debug)]
        #[repr(u8)]
        pub(super) enum HotRole {
            $($fv,)*
            $($sv,)*
            $($ov,)*
        }

        impl HotRole {
            pub(super) const ALL: &'static [Self] =
                &[$(Self::$fv,)* $(Self::$sv,)* $(Self::$ov,)*];
            pub(super) const COUNT: usize =
                [$(stringify!($fv),)* $(stringify!($sv),)* $(stringify!($ov),)*].len();

            #[cfg(test)]
            pub(super) fn names(self) -> (&'static str, Option<&'static str>) {
                match self {
                    $(Self::$fv => ($frole, Some($fallback)),)*
                    $(Self::$sv => ($srole, Some($srole)),)*
                    $(Self::$ov => ($orole, None),)*
                }
            }

            fn resolve(
                self,
                roles: &FxHashMap<String, Sprite>,
                sprites: &FxHashMap<String, Sprite>,
            ) -> Option<Sprite> {
                match self {
                    $(Self::$fv => roles
                        .get($frole)
                        .or_else(|| sprites.get($fallback))
                        .copied(),)*
                    $(Self::$sv => roles
                        .get($srole)
                        .or_else(|| sprites.get($srole))
                        .copied(),)*
                    $(Self::$ov => roles.get($orole).copied(),)*
                }
            }
        }
    };
}

define_hot_roles! {
    fallback: {
        TapLocal => ("tap_local", "obj_normal_red"),
        TapOpponent => ("tap_opponent", "obj_normal_blue"),
        SlideLocal => ("slide_local", "obj_normal_red"),
        SlideOpponent => ("slide_opponent", "obj_normal_blue"),
        TopLocal => ("top_local", "obj_top_red"),
        TopOpponent => ("top_opponent", "obj_top_blue"),
        GoldLocal => ("gold_local", "obj_gold_red"),
        GoldOpponent => ("gold_opponent", "obj_gold_blue"),
        ChainLocal => ("chain_local", "eff_chain_red"),
        ChainOpponent => ("chain_opponent", "eff_chain_blue"),
        DoujiRingClassic => ("douji_ring_classic", "eff_douji_classic"),
        DoujiRingDiagonalRed => ("douji_ring_diagonal_red", "eff_douji_naname_red"),
        DoujiRingDiagonalBlue => ("douji_ring_diagonal_blue", "eff_douji_naname_blue"),
        DoujiRing => ("douji_ring", "eff_douji_normal"),
        CollectionWideBig0 => ("collection_wide_big_0", "ef_jc_bigbang_00"),
        CollectionWideBig1 => ("collection_wide_big_1", "ef_jc_bigbang_01"),
        CollectionWideBig2 => ("collection_wide_big_2", "ef_jc_bigbang_02"),
        CollectionWideSmall0 => ("collection_wide_small_0", "ef_jc_bigbang_s_00"),
        CollectionWideSmall1 => ("collection_wide_small_1", "ef_jc_bigbang_s_01"),
        CollectionWideSmall2 => ("collection_wide_small_2", "ef_jc_bigbang_s_02"),
        CollectionRing => ("collection_ring", "ef_jc_ring"),
        WideBigLocal => ("wide_big_local", "obj_bigbang_big_red"),
        WideBigOpponent => ("wide_big_opponent", "obj_bigbang_big_blue"),
        WideSmallLocal => ("wide_small_local", "obj_bigbang_small_red"),
        WideSmallOpponent => ("wide_small_opponent", "obj_bigbang_small_blue"),
        LongHeadLocal => ("long_head_local", "long_head_red"),
        LongHeadOpponent => ("long_head_opponent", "long_head_blue"),
        LongHeadTopLocal => ("long_head_top_local", "long_head_top_red"),
        LongHeadTopOpponent => ("long_head_top_opponent", "long_head_top_blue"),
        LongHeadBgTop => ("long_head_bg_top", "long_head_bg_top"),
        LongBodyTop => ("long_body_top", "long_body_top"),
        LongTailTop => ("long_tail_top", "long_tail_top"),
        LongTailBgTop => ("long_tail_bg_top", "long_tail_bg_top"),
        LongHeadBgLocal => ("long_head_bg_local", "long_head_bg_red"),
        LongBodyLocal => ("long_body_local", "long_body_red"),
        LongTailLocal => ("long_tail_local", "long_tail_red"),
        LongTailBgLocal => ("long_tail_bg_local", "long_tail_bg_red"),
        LongHeadBgOpponent => ("long_head_bg_opponent", "long_head_bg_blue"),
        LongBodyOpponent => ("long_body_opponent", "long_body_blue"),
        LongTailOpponent => ("long_tail_opponent", "long_tail_blue"),
        LongTailBgOpponent => ("long_tail_bg_opponent", "long_tail_bg_blue"),
        HoldTailLightRed => ("hold_tail_light_red", "hold_tail_light_red"),
        HoldTailLightBlue => ("hold_tail_light_blue", "hold_tail_light_blue"),
        SwitchBodyOn => ("switch_body_on", "swich_long_body_on"),
        SwitchBodyOff => ("switch_body_off", "swich_long_body_off"),
        SwitchTailBgTop => ("switch_tail_bg_top", "long_tail_bg_switch"),
        SwitchTailBgLocal => ("switch_tail_bg_local", "long_tail_bg_switch"),
        SwitchTailBgOpponent => ("switch_tail_bg_opponent", "long_tail_bg_switch"),
        SwitchTailTop => ("switch_tail_top", "long_tail_switch"),
        SwitchTailLocal => ("switch_tail_local", "long_tail_switch"),
        SwitchTailOpponent => ("switch_tail_opponent", "long_tail_switch"),
        SwitchHeadOn => ("switch_head_on", "swich_on"),
        SwitchHeadOff => ("switch_head_off", "swich_off_00"),
        SwitchHeadOnHighlight => ("switch_head_on_highlight", "swich_eff_on"),
        SwitchHeadGlint => ("switch_head_glint", "swich_eff"),
        SwitchHeadOffOverlay => ("switch_head_off_overlay", "swich_off_01"),
        LineTopParts => ("line_top_parts", "line_top_parts"),
        LineTopRedMarkYou => ("line_top_red_mark_you", "line_top_red_mark_you"),
        LineTopRedMarkRival => ("line_top_red_mark_rival", "line_top_red_mark_rival"),
        LineTopBlueMarkYou => ("line_top_blue_mark_you", "line_top_blue_mark_you"),
        LineTopBlueMarkRival => ("line_top_blue_mark_rival", "line_top_blue_mark_rival"),
        LineTopRed => ("line_top_red", "line_top_red"),
        LineTopBlue => ("line_top_blue", "line_top_blue"),
        LineTopEff => ("line_top_eff", "line_top_eff"),
        DamageEffRed => ("damage_eff_red", "damage_eff_red"),
        DamageEffBlue => ("damage_eff_blue", "damage_eff_blue"),
        TopAssistBg => ("top_assist_bg", "top_assist_bg"),
        TopAssistLine => ("top_assist_line", "top_assist_line"),
        JudgeBgLocal => ("judge_bg_local", "line_normal_red_bg"),
        JudgeLineLocal => ("judge_line_local", "line_normal_red"),
        JudgeBgOpponent => ("judge_bg_opponent", "line_normal_blue_bg"),
        JudgeLineOpponent => ("judge_line_opponent", "line_normal_blue"),
    }
    same: {
        GlyphClGauge => "cl_gauge",
        GlyphClGaugeLine => "cl_gauge_line",
        GlyphJrRed => "jr_gauge_tubu_red",
        GlyphJrBlue => "jr_gauge_tubu_blue",
        GlyphFullCombo0 => "fullcombo_text_00",
        GlyphFullCombo1 => "fullcombo_text_01",
        GlyphFullCombo2 => "fullcombo_text_02",
        GlyphFullCombo3 => "fullcombo_text_03",
        GlyphFullCombo4 => "fullcombo_text_04",
        GlyphFullCombo5 => "fullcombo_text_05",
        GlyphFullCombo6 => "fullcombo_text_06",
        GlyphExcellent0 => "exc_text_00",
        GlyphExcellent1 => "exc_text_01",
        GlyphExcellent2 => "exc_text_02",
        GlyphExcellent3 => "exc_text_03",
        GlyphJudgeJust0 => "judge_just_00",
        GlyphJudgeJust1 => "judge_just_01",
        GlyphJudgeJust2 => "judge_just_02",
        GlyphJudgeJust3 => "judge_just_03",
        GlyphJudgeGreat => "judge_great",
        GlyphJudgeGood => "judge_good",
        GlyphJudgeKeep => "judge_keep",
        GlyphJudgeMiss => "judge_miss",
        FinishBeamRed => "fullcombo_line_red",
        FinishBeamBlue => "fullcombo_line_blue",
        FinishBeamYellow => "fullcombo_line_yellow",
        FinishBeamGreen => "fullcombo_line_green",
        FinishBeamPurple => "fullcombo_line_purple",
    }
    role_only: {
        HoldLoopSparks => "hold_loop_sparks",
        HoldLoopRing => "hold_loop_ring",
        HoldLoopGlow => "hold_loop_glow",
        SubRingUp => "sub_ring_up",
        SubRingDown => "sub_ring_down",
        SubRing => "sub_ring",
        HitSparks => "hit_sparks",
        HitColumn => "hit_column",
        HitBurstLocal => "hit_burst_local",
        HitBurstOpponent => "hit_burst_opponent",
        SlideBurstFlash => "slide_burst_flash",
        SlideBurstColumn => "slide_burst_column",
        SlideBurstOrbit => "slide_burst_orbit",
        SlideBurstStreaks => "slide_burst_streaks",
        SlideBurstEmbers => "slide_burst_embers",
        MissSparks => "miss_sparks",
        MissFlare => "miss_flare",
    }
}

pub(super) struct HotSprites {
    items: [Option<HotSprite>; HotRole::COUNT],
    slide_sparks: [Option<HotSprite>; 60],
    hud: super::gauges::HotHud,
    reflec: super::reflec::HotReflec,
    finish_burst: super::finish_burst::HotFinishBurst,
    ready: Option<[Sprite; 6]>,
}

#[derive(Clone, Copy)]
struct HotSprite {
    sprite: Sprite,
    uv: [f32; 4],
}

impl HotSprites {
    fn build(
        roles: &FxHashMap<String, Sprite>,
        sprites: &FxHashMap<String, Sprite>,
        atlas_w: u32,
        atlas_h: u32,
    ) -> Self {
        let mut items = [None; HotRole::COUNT];
        for role in HotRole::ALL {
            items[*role as usize] = role.resolve(roles, sprites).map(|sprite| HotSprite {
                sprite,
                uv: sprite_uv(sprite, atlas_w, atlas_h),
            });
        }
        let slide_sparks = std::array::from_fn(|pose| {
            let name = format!("eff_bt_{pose:02}");
            roles
                .get(&name)
                .or_else(|| sprites.get(&name))
                .copied()
                .or_else(|| {
                    roles
                        .get("slide_sparks")
                        .and_then(|sheet| sheet.cell(pose as u32, 10, 6))
                })
                .map(|sprite| HotSprite {
                    sprite,
                    uv: sprite_uv(sprite, atlas_w, atlas_h),
                })
        });
        Self {
            items,
            slide_sparks,
            hud: super::gauges::build_hot(roles, sprites),
            reflec: super::reflec::build_hot(roles, sprites),
            finish_burst: super::finish_burst::build_hot(roles, sprites),
            ready: super::ready::build_hot(roles, sprites),
        }
    }

    fn get(&self, role: HotRole) -> Option<&Sprite> {
        self.items[role as usize].as_ref().map(|hot| &hot.sprite)
    }

    fn get_uv(&self, role: HotRole) -> Option<(&Sprite, [f32; 4])> {
        self.items[role as usize]
            .as_ref()
            .map(|hot| (&hot.sprite, hot.uv))
    }
}

fn sprite_uv(sprite: Sprite, atlas_w: u32, atlas_h: u32) -> [f32; 4] {
    [
        sprite.x as f32 / atlas_w as f32,
        sprite.y as f32 / atlas_h as f32,
        (sprite.x + sprite.w) as f32 / atlas_w as f32,
        (sprite.y + sprite.h) as f32 / atlas_h as f32,
    ]
}

pub(super) fn resolve_roles(
    roles: FxHashMap<String, String>,
    sprites: &FxHashMap<String, Sprite>,
) -> FxHashMap<String, Sprite> {
    roles
        .into_iter()
        .filter_map(|(role, name)| sprites.get(&name).copied().map(|sprite| (role, sprite)))
        .collect()
}

pub(super) fn resolve_role_or(
    roles: &FxHashMap<String, Sprite>,
    sprites: &FxHashMap<String, Sprite>,
    name: &str,
) -> Option<Sprite> {
    roles.get(name).or_else(|| sprites.get(name)).copied()
}

pub(super) fn resolve_role(roles: &FxHashMap<String, Sprite>, name: &str) -> Option<Sprite> {
    roles.get(name).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hot_roles_match_manifest_lookup_semantics() {
        let manifest: SkinManifest =
            serde_json::from_str(include_str!("../../../../assets/skin/atlas.json")).unwrap();
        let roles = resolve_roles(manifest.roles, &manifest.sprites);
        let skin = Skin {
            sprites: manifest.sprites,
            roles,
            atlas_w: manifest.atlas.width,
            atlas_h: manifest.atlas.height,
            has_counter_row: false,
            score_panel: Default::default(),
            hot: Default::default(),
        };
        for &role in HotRole::ALL {
            let (name, fallback) = role.names();
            let expected = match fallback {
                Some(fallback) => skin.role_or(name, fallback),
                None => skin.role(name),
            };
            assert_eq!(skin.hot(role), expected, "{role:?}");
        }
        for pose in 0..60 {
            let name = format!("eff_bt_{pose:02}");
            let expected = skin.role_or(&name, &name).copied().or_else(|| {
                skin.role("slide_sparks")
                    .and_then(|sheet| sheet.cell(pose as u32, 10, 6))
            });
            assert_eq!(
                skin.slide_spark_uv(pose).map(|(sprite, _)| *sprite),
                expected,
                "pose {pose}"
            );
        }
    }
}
