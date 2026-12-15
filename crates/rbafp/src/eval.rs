//! Timeline evaluation. Semantics follow `docs/anim-format.md` §3: per-step single-frame advance,
//! orphan tags, independent clip clocks and missing-field inheritance on update.
//!
//! Evidence discipline: the evaluator mirrors the behaviour model of the public-domain reference
//! implementation cross-checked against this game's data; items not yet REA-confirmed at source
//! level are marked UNVERIFIED in comments and tracked in the knowledge ledger.

mod display;
mod registry;

pub use display::{flatten, DisplayLeaf};
pub use registry::Character;
use registry::{register_characters, validate_timeline};

use crate::bytecode::{decode, Action, Playback};
use crate::ir::{FrameRow, IrTag, PlaceObject, Scene};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::projection::Camera;
pub use crate::projection::Matrix;

/// One instantiated object on a clip's display list.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedObject {
    pub object_id: u16,
    pub character_id: u16,
    pub movie_name: Option<String>,
    pub placed_frame: u32,
    pub properties: AepProperties,
    pub depth: u16,
    pub matrix: Matrix,
    depth_axis: [f32; 3],
    pub rotation_origin: Option<Vec<f32>>,
    pub projection: String,
    pub mult_color: [f32; 4],
    pub add_color: [f32; 4],
    pub blend: u8,
    pub visible: bool,
    pub kind: PlacedKind,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct AepProperties {
    pub set_frame: Option<i32>,
    pub rect_mask: Option<[f32; 4]>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlacedKind {
    Shape { shape_id: u16 },
    Clip(Box<ClipInstance>),
    Dummy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seek {
    Shallow,
    Deep,
}

#[derive(Clone, Copy)]
pub enum ClipKind {
    Root,
    Child,
}

#[derive(Clone, Copy)]
enum FrameActions {
    Skip,
    Execute,
}

/// A sprite (or root scene) instance under evaluation.
#[derive(Debug, Clone)]
pub struct ClipInstance {
    pub frames: Rc<Vec<FrameRow>>,
    pub labels: Rc<BTreeMap<String, u16>>,
    pub tags: Rc<Vec<IrTag>>,
    pub frame: u32,
    pub playing: bool,
    pub requested_frame: Option<u32>,
    /// A deep label seek aligns the children attached at the destination frame.
    deep_seek: bool,
    /// Tag indices not yet executed; seed with every index and consume as frames run.
    pub unplayed_tags: BTreeSet<u32>,
    pub placed: Vec<PlacedObject>,
    cameras: BTreeMap<u16, Camera>,
    pub is_root: bool,
    pub properties: AepProperties,
    /// Script-defined integer fields belong to this particular movie instance.
    pub integer_members: BTreeMap<String, i32>,
    parent_playing: Option<PlayCommand>,
}

// A checkpoint of an instance shares the immutable definitions with its source.
// Comparing the complete mutable state also detects active child timelines
// under a stopped parent and members that survive a root rewind.
impl PartialEq for ClipInstance {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.tags, &other.tags)
            && Rc::ptr_eq(&self.frames, &other.frames)
            && Rc::ptr_eq(&self.labels, &other.labels)
            && self.frame == other.frame
            && self.playing == other.playing
            && self.requested_frame == other.requested_frame
            && self.deep_seek == other.deep_seek
            && self.placed == other.placed
            && self.cameras == other.cameras
            && self.properties == other.properties
            && self.integer_members == other.integer_members
            && self.parent_playing == other.parent_playing
            && self.is_root == other.is_root
            && self.unplayed_tags == other.unplayed_tags
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum PlayCommand {
    Set(Playback),
    Deep(Playback),
}

#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    UpdateTargetMissing { object_id: u16, depth: u16 },
    UnknownCharacter(u16),
    UnsupportedOpcode(u8),
    UnsupportedBlend(u8),
    BytecodeUnsupported(&'static str),
    ShapeMissing(u16),
    DataError(String),
}

impl std::fmt::Display for EvalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EvalError::UpdateTargetMissing { object_id, depth } => {
                write!(
                    f,
                    "update targets missing object {object_id} at depth {depth}"
                )
            }
            EvalError::UnknownCharacter(id) => write!(f, "place references unknown character {id}"),
            EvalError::UnsupportedOpcode(op) => write!(f, "unsupported AP2 opcode {op:#04x}"),
            EvalError::UnsupportedBlend(b) => write!(f, "unsupported blend mode {b}"),
            EvalError::BytecodeUnsupported(what) => write!(f, "unsupported bytecode: {what}"),
            EvalError::ShapeMissing(id) => write!(f, "geo shape {id} missing"),
            EvalError::DataError(msg) => write!(f, "ir data error: {msg}"),
        }
    }
}

impl std::error::Error for EvalError {}

/// A scene instantiated for evaluation. Owns the character registry resolved from the scene's
/// tags plus the root clip.
pub struct SceneInstance {
    pub registry: BTreeMap<u16, Character>,
    pub root: ClipInstance,
}

impl SceneInstance {
    /// Build the character registry by scanning all define tags (root + nested, recursively),
    /// computing sprite anchors from first-frame content bounds (data-verified centre-pivot
    /// semantics). Imported ids resolve to `Character::Dummy`.
    pub fn new(scene: &Scene) -> Result<Self, EvalError> {
        let mut registry = BTreeMap::new();
        for (key, import) in &scene.imported_tags {
            let id = key
                .parse()
                .map_err(|_| EvalError::DataError(format!("invalid import id {key}")))?;
            if import.as_slice() != ["aeplib", "aeplib"] {
                return Err(EvalError::DataError(format!(
                    "unresolved import {import:?}"
                )));
            }
            registry.insert(id, Character::Dummy);
        }
        validate_timeline(&scene.frames, &scene.tags, &scene.labels)?;
        register_characters(&scene.tags, scene, &mut registry)?;
        let frames = Rc::new(scene.frames.clone());
        let tags = Rc::new(scene.tags.clone());
        let labels = Rc::new(scene.labels.clone());
        let root = ClipInstance::new(frames, labels, tags, ClipKind::Root);
        Ok(SceneInstance { registry, root })
    }

    /// Advance every clip in the tree by one step, mirroring the arcade's per-display-step
    /// frame advance. Errors abort the step (unknown data must never silently pass, F12).
    pub fn step(&mut self) -> Result<(), EvalError> {
        let registry = &self.registry;
        step_clip(&mut self.root, registry)
    }

    pub fn frame(&self) -> u32 {
        self.root.frame
    }
}

impl ClipInstance {
    /// A named attachment and a shape at the same depth see the same camera.
    pub fn placement_matrix(&self, obj: &PlacedObject) -> Matrix {
        if obj.projection == "perspective" {
            self.cameras
                .range(..=obj.depth)
                .next_back()
                .map_or(obj.matrix, |(_, camera)| {
                    camera.project(obj.matrix, obj.depth_axis)
                })
        } else {
            obj.matrix
        }
    }

    pub fn new(
        frames: Rc<Vec<FrameRow>>,
        labels: Rc<BTreeMap<String, u16>>,
        tags: Rc<Vec<IrTag>>,
        kind: ClipKind,
    ) -> Self {
        let unplayed_tags = tags.iter().map(|t| t.index()).collect();
        ClipInstance {
            frames,
            labels,
            tags,
            frame: 0,
            playing: true,
            requested_frame: None,
            deep_seek: false,
            unplayed_tags,
            placed: Vec::new(),
            cameras: BTreeMap::new(),
            is_root: matches!(kind, ClipKind::Root),
            properties: AepProperties::default(),
            integer_members: BTreeMap::new(),
            parent_playing: None,
        }
    }

    pub fn total_frames(&self) -> u32 {
        self.frames.len() as u32
    }

    pub fn finished(&self) -> bool {
        self.frame >= self.total_frames()
    }

    pub fn goto_label(&mut self, label: &str, seek: Seek) -> Result<(), EvalError> {
        let target = self
            .labels
            .get(label)
            .ok_or_else(|| EvalError::DataError(format!("missing frame label {label}")))?;
        let frame = u32::from(*target) + 1;
        self.playing = true;
        self.requested_frame = Some(frame);
        self.deep_seek = matches!(seek, Seek::Deep);
        if matches!(seek, Seek::Shallow) {
            sync_children(self, frame, Seek::Shallow);
        }
        Ok(())
    }

    fn rewind(&mut self) {
        self.frame = 0;
        self.unplayed_tags = self.tags.iter().map(|t| t.index()).collect();
        self.placed.clear();
        self.cameras.clear();
    }
}

/// Advance one clip (and, depth-first, its child clips) by one step.
fn step_clip(
    clip: &mut ClipInstance,
    registry: &BTreeMap<u16, Character>,
) -> Result<(), EvalError> {
    let total = clip.total_frames();
    if clip.requested_frame.is_none() && clip.playing && total > 0 {
        //, libafp : a running multi-frame child wraps
        // independently of its parent's clock. A one-frame timeline stays
        // instantiated, so its children can continue to advance.
        if total > 1 && clip.finished() {
            clip.rewind();
        }
        clip.requested_frame = Some((clip.frame + 1).min(total));
    }
    let mut visited = BTreeSet::new();
    while let Some(target) = clip.requested_frame.take() {
        let deep = std::mem::take(&mut clip.deep_seek);
        if target == clip.frame {
            if deep {
                sync_children(clip, target, Seek::Deep);
            }
            break;
        }
        if target == 0 || target > total || !visited.insert(target) {
            return Err(EvalError::DataError(format!(
                "invalid or cyclic frame request {target}"
            )));
        }
        if target < clip.frame {
            clip.rewind();
        }
        while clip.frame < target {
            clip.frame += 1;
            let actions = if clip.frame == target {
                FrameActions::Execute
            } else {
                FrameActions::Skip
            };
            execute_frame(clip, registry, actions)?;
        }
        // libafp applies the parent's frame tags before traversing
        // its display list. A backward seek can recreate the entire subtree.
        if deep {
            sync_children(clip, target, Seek::Deep);
        }
    }
    for index in 0..clip.placed.len() {
        let obj = &mut clip.placed[index];
        if let PlacedKind::Clip(child) = &mut obj.kind {
            step_clip(child, registry)?;
            if let Some(command) = child.parent_playing.take() {
                if obj.movie_name.as_deref() == Some("aep_dummy") {
                    match command {
                        PlayCommand::Set(playback) => clip.playing = playback == Playback::Running,
                        PlayCommand::Deep(playback) => set_tree_playing(clip, playback),
                    }
                }
            }
        }
    }
    Ok(())
}

/// Execute the tags of the frame about to be shown: the frame row interval plus orphan tags
/// (unplayed indices earlier than the interval, typically character definitions).
fn execute_frame(
    clip: &mut ClipInstance,
    registry: &BTreeMap<u16, Character>,
    actions: FrameActions,
) -> Result<(), EvalError> {
    let frame_index = clip.frame - 1;
    let Some(row) = clip.frames.get(frame_index as usize).copied() else {
        return Ok(());
    };
    let mut indices: Vec<u32> = clip
        .unplayed_tags
        .iter()
        .copied()
        .filter(|&i| i < row.start)
        .collect();
    for idx in row.start..row.start.saturating_add(row.count) {
        indices.push(idx);
    }
    indices.sort_unstable();
    indices.dedup();

    let tags = Rc::clone(&clip.tags);
    for idx in indices {
        clip.unplayed_tags.remove(&idx);
        let Some(tag) = tags.get(idx as usize) else {
            return Err(EvalError::DataError(format!(
                "frame references missing tag {idx}"
            )));
        };
        if matches!(actions, FrameActions::Execute) || !matches!(tag, IrTag::DoAction { .. }) {
            execute_tag(tag, clip, registry)?;
        }
    }
    Ok(())
}

fn execute_tag(
    tag: &IrTag,
    clip: &mut ClipInstance,
    registry: &BTreeMap<u16, Character>,
) -> Result<(), EvalError> {
    match tag {
        IrTag::Shape { .. } | IrTag::DefineSprite { .. } => Ok(()),
        IrTag::PlaceObject(place) => execute_place(place, clip, registry),
        IrTag::RemoveObject {
            object_id, depth, ..
        } => {
            execute_remove(*object_id, *depth, clip);
            Ok(())
        }
        IrTag::DoAction {
            bytecode_hex,
            constants,
            ..
        } => {
            for action in decode(bytecode_hex, constants)? {
                apply_action(clip, action)?;
            }
            Ok(())
        }
        IrTag::PlaceCamera {
            depth,
            position,
            focal_length,
            ..
        } => clip
            .cameras
            .entry(*depth)
            .or_default()
            .update(*position, *focal_length),
        IrTag::Unknown => Err(EvalError::DataError("unknown tag kind in stream".into())),
    }
}

fn execute_place(
    place: &PlaceObject,
    clip: &mut ClipInstance,
    registry: &BTreeMap<u16, Character>,
) -> Result<(), EvalError> {
    if let Some(blend) = place.blend {
        if !matches!(blend, 0..=3 | 5 | 6 | 8 | 9 | 13 | 70 | 75) {
            return Err(EvalError::UnsupportedBlend(blend));
        }
    }
    let new_matrix = Matrix {
        a: place.transform.a,
        b: place.transform.b,
        c: place.transform.c,
        d: place.transform.d,
        tx: place.transform.tx,
        ty: place.transform.ty,
        ..Matrix::IDENTITY
    };

    if place.update {
        let pos = clip
            .placed
            .iter()
            .rposition(|o| o.object_id == place.object_id && o.depth == place.depth);
        let Some(idx) = pos else {
            return Err(EvalError::UpdateTargetMissing {
                object_id: place.object_id,
                depth: place.depth,
            });
        };
        let obj = &mut clip.placed[idx];
        if place.has_transform {
            let parts = place.matrix_parts;
            if parts.scale || parts.scale_fine {
                obj.matrix.a = new_matrix.a;
                obj.matrix.d = new_matrix.d;
            }
            if parts.rotate || parts.rotate_fine {
                obj.matrix.b = new_matrix.b;
                obj.matrix.c = new_matrix.c;
            }
            if parts.translate {
                obj.matrix.tx = new_matrix.tx;
                obj.matrix.ty = new_matrix.ty;
            }
            if place.projection != "none" {
                obj.projection.clone_from(&place.projection);
            }
        }
        if let Some(basis) = place.basis3d {
            obj.depth_axis[0] = basis[2];
            obj.depth_axis[1] = basis[5];
        }
        if place.matrix_parts.translate {
            obj.depth_axis[2] = place.transform.tz;
        }
        if place.has_color {
            // libafp initializes an identity transform and copies
            // all eight channels when flag 8 is set. The IR already expands
            // omitted multiplier/addend fields to one and zero.
            obj.mult_color = place.mult_color;
            obj.add_color = place.add_color;
        }
        if place.has_blend {
            obj.blend = place.blend.unwrap_or(obj.blend);
        }
        if place.has_rotation_origin {
            obj.rotation_origin.clone_from(&place.rotation_origin);
        }
        if let Some(src) = place.source_tag_id {
            let character = registry.get(&src).ok_or(EvalError::UnknownCharacter(src))?;
            if obj.character_id != src {
                obj.character_id = src;
                obj.properties = AepProperties::default();
                obj.placed_frame = clip.frame;
                obj.kind = instantiate(character);
            }
        }
        Ok(())
    } else {
        let src = place.source_tag_id.ok_or_else(|| {
            EvalError::DataError("place without source and without update".into())
        })?;
        let character = registry.get(&src).ok_or(EvalError::UnknownCharacter(src))?;
        let mut obj = PlacedObject {
            object_id: place.object_id,
            character_id: src,
            movie_name: place.movie_name.clone(),
            placed_frame: clip.frame,
            properties: AepProperties::default(),
            depth: place.depth,
            matrix: new_matrix,
            depth_axis: place.basis3d.map_or([0.0, 0.0, place.transform.tz], |b| {
                [b[2], b[5], place.transform.tz]
            }),
            rotation_origin: place.rotation_origin.clone(),
            projection: place.projection.clone(),
            mult_color: if place.has_color {
                place.mult_color
            } else {
                [1.0, 1.0, 1.0, 1.0]
            },
            add_color: if place.has_color {
                place.add_color
            } else {
                [0.0, 0.0, 0.0, 0.0]
            },
            blend: place.blend.unwrap_or(0),
            visible: true,
            kind: instantiate(character),
        };
        for trig in &place.triggers {
            if trig.event_flags != 1 {
                return Err(EvalError::BytecodeUnsupported("clip event type"));
            }
            for action in decode(&trig.bytecode_hex, &trig.constants)? {
                match &mut obj.kind {
                    PlacedKind::Clip(child) => apply_action(child, action)?,
                    _ => apply_property(&mut obj.properties, action)?,
                }
            }
        }
        clip.placed.push(obj);
        Ok(())
    }
}

fn execute_remove(object_id: u16, depth: u16, clip: &mut ClipInstance) {
    if object_id != 0 {
        clip.placed
            .retain(|o| !(o.object_id == object_id && o.depth == depth));
    } else if let Some(pos) = clip.placed.iter().rposition(|o| o.depth == depth) {
        clip.placed.remove(pos);
    }
}

fn apply_property(properties: &mut AepProperties, action: Action) -> Result<(), EvalError> {
    match action {
        Action::SetFrameProperty(frame) => properties.set_frame = Some(frame),
        Action::RectMask(mask) => properties.rect_mask = Some(mask),
        _ => return Err(EvalError::DataError("timeline action on leaf".into())),
    }
    Ok(())
}

fn aep_child(clip: &ClipInstance) -> bool {
    clip.placed
        .first()
        .and_then(|obj| obj.movie_name.as_deref())
        == Some("aep_dummy")
}

fn apply_action(clip: &mut ClipInstance, action: Action) -> Result<(), EvalError> {
    match action {
        Action::SetPlaying(playback) => clip.playing = playback == Playback::Running,
        Action::AepPlaying(playback) => {
            clip.playing = playback == Playback::Running;
            clip.parent_playing = Some(PlayCommand::Set(playback));
            for obj in &mut clip.placed {
                if let PlacedKind::Clip(child) = &mut obj.kind {
                    if aep_child(child) {
                        child.playing = clip.playing;
                    }
                }
            }
        }
        Action::DeepPlaying(playback) => {
            // targets the parent when invoked from aep_dummy.
            set_tree_playing(clip, playback);
            clip.parent_playing = Some(PlayCommand::Deep(playback));
        }
        Action::Goto { label, deep } => {
            let seek = if deep { Seek::Deep } else { Seek::Shallow };
            clip.goto_label(&label, seek)?;
        }
        Action::ChildGoto {
            depth,
            frame,
            playing,
        } => {
            if let Some(child) = child_at_depth(clip, depth) {
                let total = child.total_frames();
                if total > 0 && frame > 0 {
                    child.playing = playing;
                    child.requested_frame = Some((frame as u32).min(total));
                    child.deep_seek = false;
                }
            }
        }
        Action::ChildMember { depth, name, value } => {
            if let Some(child) = child_at_depth(clip, depth) {
                child.integer_members.insert(name, value);
            }
        }
        other => apply_property(&mut clip.properties, other)?,
    }
    Ok(())
}

fn child_at_depth(clip: &mut ClipInstance, depth: u16) -> Option<&mut ClipInstance> {
    // At an occupied depth moves the old instance out of the slot.
    let obj = clip.placed.iter_mut().rfind(|obj| obj.depth == depth)?;
    match &mut obj.kind {
        PlacedKind::Clip(child) => Some(child),
        _ => None,
    }
}

fn set_tree_playing(clip: &mut ClipInstance, playback: Playback) {
    // / visit every currently attached movie clip.
    clip.playing = playback == Playback::Running;
    for obj in &mut clip.placed {
        if let PlacedKind::Clip(child) = &mut obj.kind {
            set_tree_playing(child, playback);
        }
    }
}

fn sync_children(clip: &mut ClipInstance, frame: u32, seek: Seek) {
    for obj in &mut clip.placed {
        if let PlacedKind::Clip(child) = &mut obj.kind {
            let total = child.total_frames();
            let deep = matches!(seek, Seek::Deep);
            if total > 0 && obj.placed_frame <= frame && (deep || aep_child(child)) {
                let offset = frame - obj.placed_frame;
                let target = if deep {
                    offset % total
                } else {
                    offset.min(total - 1)
                } + 1;
                child.playing = true;
                child.requested_frame = Some(target);
                child.deep_seek = deep && total > 1;
            }
        }
    }
}

fn instantiate(character: &Character) -> PlacedKind {
    match character {
        Character::Shape { shape_id, .. } => PlacedKind::Shape {
            shape_id: *shape_id,
        },
        Character::Sprite {
            frames,
            labels,
            tags,
            ..
        } => PlacedKind::Clip(Box::new(ClipInstance::new(
            Rc::clone(frames),
            Rc::clone(labels),
            Rc::clone(tags),
            ClipKind::Child,
        ))),
        Character::Dummy => PlacedKind::Dummy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn placed(index: u32, character: u16, name: &str) -> IrTag {
        serde_json::from_value(json!({
            "kind":"place_object","tag_id":127,"index":index,"object_id":index,"depth":index,
            "source_tag_id":character,"movie_name":name,"update":false,"projection":"none",
            "transform":{"a":1,"b":0,"c":0,"d":1,"tx":0,"ty":0,"tz":0},
            "mult_color":[1,1,1,1],"add_color":[0,0,0,0],"color_present":false,
            "has_color":false,"has_transform":false,"has_blend":false,
            "has_rotation_origin":false,"unhandled_flags":0
        }))
        .unwrap()
    }

    fn sprite(id: u16, tags: Vec<IrTag>, counts: &[u32]) -> IrTag {
        let mut start = 0;
        let frames = counts
            .iter()
            .map(|&count| {
                let row = FrameRow { start, count };
                start += count;
                row
            })
            .collect();
        IrTag::DefineSprite {
            tag_id: 121,
            index: u32::from(id) - 1,
            sprite_id: id,
            frames,
            labels: BTreeMap::new(),
            tags,
        }
    }

    #[test]
    fn child_clock_wraps_under_a_single_frame_parent() {
        let mut scene: Scene = serde_json::from_value(json!({
            "name":"demo","exported_name":"demo","fps":60,"rect":[0,8,0,8],
            "width":8,"height":8,"frames":[{"start":0,"count":3}],"tags":[]
        }))
        .unwrap();
        scene.tags = vec![
            sprite(1, Vec::new(), &[0, 0, 0]),
            sprite(2, vec![placed(0, 1, "lamp")], &[1]),
            placed(2, 2, "panel"),
        ];
        let mut instance = SceneInstance::new(&scene).unwrap();
        for expected in [1, 2, 3, 1, 2, 3, 1] {
            instance.step().unwrap();
            let panel = child_at_depth(&mut instance.root, 2).unwrap();
            assert_eq!(child_at_depth(panel, 0).unwrap().frame, expected);
        }
    }

    #[test]
    fn deep_stop_targets_only_the_attached_tree_unless_called_from_aep_dummy() {
        for (name, expected_root) in [("ordinary", true), ("aep_dummy", false)] {
            let mut scene: Scene = serde_json::from_value(json!({
                "name":"demo","exported_name":"demo","fps":60,"rect":[0,20,0,20],
                "width":20,"height":20,"frames":[{"start":0,"count":5},{"start":5,"count":0}],
                "tags":[]
            }))
            .unwrap();
            let stop = IrTag::DoAction {
                tag_id: 122,
                index: 1,
                bytecode_hex: "ff0043030c070000000113900e43012714320d00".into(),
                constants: Vec::new(),
            };
            scene.tags = vec![
                sprite(1, Vec::new(), &[]),
                sprite(2, vec![placed(0, 1, "leaf"), stop], &[1, 1]),
                sprite(3, Vec::new(), &[0, 0]),
                placed(3, 2, name),
                placed(4, 3, "sibling"),
            ];
            let mut instance = SceneInstance::new(&scene).unwrap();
            instance.step().unwrap();
            instance.step().unwrap();
            assert_eq!(instance.root.playing, expected_root);
            assert_eq!(
                child_at_depth(&mut instance.root, 4).unwrap().playing,
                expected_root
            );
            let child = child_at_depth(&mut instance.root, 3).unwrap();
            assert!(!child.playing);
            assert!(!child_at_depth(child, 0).unwrap().playing);
            apply_action(&mut instance.root, Action::DeepPlaying(Playback::Running)).unwrap();
            let child = child_at_depth(&mut instance.root, 3).unwrap();
            assert!(child.playing);
            assert!(child_at_depth(child, 0).unwrap().playing);
        }
    }
}
