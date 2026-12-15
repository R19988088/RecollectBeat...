use super::*;

/// Horizontal motion of the ten HUD children placed by `gmparts/gmbase_00`.
///
/// CStage creates this layer during stage setup (REA ). The layer is a
/// normal AFP movie, so its root advances once per display step. The authored
/// root timeline has 36 steps: five at x=384, then a decaying swing that reaches
/// 344 on step 8, 420 on step 15 and 381.55 on step 35. A `do_action` on root
/// frame 2 stops the timeline there, so none of the swing plays by itself; the
/// labels `off` (frame 1) and `on` (frame 4) are its jump targets. A shake is a
/// jump to `on`: the swing plays once, the timeline wraps onto the stopped frame
/// and the HUD is back at rest. That reading follows from the timeline alone and
/// is not sampled on the cabinet.
///
/// The shake is the cabinet's "bigbang object effect (screen shake)", the switch
/// of customize page 4 (docs/ui-design.md). It plays for a local bigbang hit and
/// at no other time (user ruling, 2026-12-11); the routine that issues the jump
/// is not located. The playback scene reports the age of the latest such hit as
/// `bigbang_hit_age`. A hit that lands mid-swing restarts the sequence, as a second
/// jump to `on` would; whether the cabinet restarts or ignores it is not sampled.
///
/// The HARD layout (`gmparts/gmbase_01`, REA `obj+0x00 == 2`) tracks
/// `reflesia_gauge_you` for the body. Its versus bar (`reflesia_life_gauge_line`)
/// is placed on a curve of its own: 0.35/0.65/0.95 px right of the body on frames
/// 5-7, then never more than 0.55 px off it for the rest of the swing, so it has
/// its own sample list.
#[derive(Clone, Debug)]
pub struct HudSwing {
    /// Translation at the `off` label: the centre while no shake runs.
    rest: f32,
    /// Translations from the `on` label to the end of the timeline.
    xs: Vec<f32>,
}

impl HudSwing {
    pub(crate) const MOVIE: &'static str = "cl_gauge_you";
    pub const HARD_MOVIE: &'static str = "reflesia_gauge_you";
    pub const HARD_BAR_MOVIE: &'static str = "reflesia_life_gauge_line";
    /// Labels of `gmbase_00`/`gmbase_01` (`off: 1, on: 4`).
    const OFF: usize = 1;
    const ON: usize = 4;
    /// Whole root timelines of the reference material, frame 0 to 35.
    const BUILTIN_X: [f32; 36] = [
        384.0, 384.0, 384.0, 384.0, 384.0, 373.65, 363.35, 353.05, 344.0, 354.85, 365.7, 376.55,
        387.4, 398.25, 409.1, 420.0, 411.65, 402.95, 394.2, 385.45, 376.7, 368.0, 372.5, 377.6,
        382.7, 387.8, 392.9, 398.0, 393.45, 388.85, 384.2, 379.6, 375.0, 376.7, 379.1, 381.55,
    ];
    /// `gmbase_01`'s versus bar: 374/364/354 on frames 5-7, then a decay of its own
    /// from frame 16 that ends at 381.75.
    const BUILTIN_BAR_X: [f32; 36] = [
        384.0, 384.0, 384.0, 384.0, 384.0, 374.0, 364.0, 354.0, 344.0, 354.85, 365.7, 376.55,
        387.4, 398.25, 409.1, 420.0, 411.3, 402.65, 394.0, 385.3, 376.65, 368.0, 373.0, 378.0,
        383.0, 388.0, 393.0, 398.0, 393.35, 388.75, 384.2, 379.6, 375.0, 377.25, 379.5, 381.75,
    ];

    fn from_timeline(timeline: &[f32]) -> Self {
        Self {
            rest: timeline[Self::OFF],
            xs: timeline[Self::ON..].to_vec(),
        }
    }

    pub fn builtin() -> Self {
        Self::from_timeline(&Self::BUILTIN_X)
    }

    /// The HARD HUD body shares gmbase_00's swing, but the sample list comes from
    /// `gmbase_01` so an external skin can author a different one.
    pub fn builtin_hard() -> Self {
        Self::from_timeline(&Self::BUILTIN_X)
    }

    pub fn builtin_hard_bar() -> Self {
        Self::from_timeline(&Self::BUILTIN_BAR_X)
    }

    pub fn compile(scene: &Scene) -> Result<Self, String> {
        Self::compile_movie(scene, Self::MOVIE)
    }

    /// Sample the authored translation of `movie` once per frame.
    ///
    /// The swing is a plain TRANSFORM sequence in the authored frame rows. It is read
    /// statically instead of from a running `SceneInstance`: gmbase_00/01 carry a
    /// `do_action` that stops their root timeline at frame 3, so a stepped movie reports
    /// the rest pose only.
    pub fn compile_movie(scene: &Scene, movie_name: &str) -> Result<Self, String> {
        use rbafp::IrTag;
        let frame_tags = |index: usize| {
            scene
                .frames
                .get(index)
                .and_then(|frame| {
                    scene
                        .tags
                        .get(frame.start as usize..(frame.start + frame.count) as usize)
                })
                .unwrap_or_default()
        };
        let label = |name: &str| {
            scene
                .labels
                .get(name)
                .copied()
                .map(usize::from)
                .filter(|&frame| frame < scene.frames.len())
                .ok_or_else(|| format!("{} lacks the {name:?} label", scene.name))
        };
        let (on, off) = (label("on")?, label("off")?);
        let mut depth = None;
        let mut tx = 0.0;
        for tag in frame_tags(0) {
            if let IrTag::PlaceObject(place) = tag {
                if place.movie_name.as_deref() == Some(movie_name) {
                    depth = Some(place.depth);
                    tx = place.transform.tx;
                }
            }
        }
        let depth = depth.ok_or_else(|| format!("{} lacks {movie_name}", scene.name))?;
        let mut timeline = Vec::with_capacity(scene.frames.len());
        for index in 0..scene.frames.len() {
            for tag in frame_tags(index) {
                if let IrTag::PlaceObject(place) = tag {
                    if place.update && place.depth == depth && place.matrix_parts.translate {
                        tx = place.transform.tx;
                    }
                }
            }
            timeline.push(tx);
        }
        Ok(Self {
            rest: timeline[off],
            xs: timeline[on..].to_vec(),
        })
    }

    /// HUD centre x `tick` steps after a shake started. A negative tick (no shake yet)
    /// and ticks past the last sample are the resting position.
    pub fn at(&self, tick: i32) -> f32 {
        usize::try_from(tick)
            .ok()
            .and_then(|index| self.xs.get(index))
            .copied()
            .unwrap_or(self.rest)
    }

    pub fn len(&self) -> usize {
        self.xs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.xs.is_empty()
    }
}

// Compare complete movie state so a stopped root can still have a running child.
// Check frame zero for one full root period, then allow an introductory sequence.
pub(crate) struct TimelineCycle {
    root_frames: usize,
    checkpoint: Option<(usize, rbafp::ClipInstance)>,
    next: usize,
}

impl TimelineCycle {
    pub(crate) fn new(root_frames: usize) -> Self {
        Self {
            root_frames,
            checkpoint: None,
            next: 0,
        }
    }

    pub(crate) fn observe(
        &mut self,
        tick: usize,
        root: &rbafp::ClipInstance,
    ) -> Result<Option<usize>, String> {
        if let Some((start, state)) = &self.checkpoint {
            if state == root {
                return Ok(Some(*start));
            }
        }
        if tick >= 4 * (u16::MAX as usize + 1) {
            return Err("timeline exceeds the compiled frame budget".into());
        }
        if tick == self.next {
            self.checkpoint = Some((tick, root.clone()));
            self.next = if tick == 0 {
                self.root_frames
            } else {
                tick * 2
            };
        }
        Ok(None)
    }
}
