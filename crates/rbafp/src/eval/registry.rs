use super::{EvalError, Matrix};
use crate::ir::{FrameRow, IrTag, Scene};
use std::collections::BTreeMap;
use std::rc::Rc;

/// A character that a `place_object` can instantiate: a leaf shape or a nested timeline.
#[derive(Debug)]
pub enum Character {
    Shape {
        shape_id: u16,
        /// Local-space bounding box (left, right, top, bottom) from the geo data.
        bbox: [f32; 4],
    },
    Sprite {
        sprite_id: u16,
        frames: Rc<Vec<FrameRow>>,
        labels: Rc<BTreeMap<String, u16>>,
        tags: Rc<Vec<IrTag>>,
        /// Anchor: centre of the first-frame content bounding box (data-verified semantics).
        anchor: [f32; 2],
    },
    /// Imported engine built-in (aeplib tag 2) — a no-render placeholder in gameplay scenes.
    Dummy,
}

impl Character {
    pub fn anchor(&self) -> [f32; 2] {
        match self {
            Character::Shape { bbox, .. } => [(bbox[0] + bbox[1]) / 2.0, (bbox[2] + bbox[3]) / 2.0],
            Character::Sprite { anchor, .. } => *anchor,
            Character::Dummy => [0.0, 0.0],
        }
    }
}

pub(super) fn validate_timeline(
    frames: &[FrameRow],
    tags: &[IrTag],
    labels: &BTreeMap<String, u16>,
) -> Result<(), EvalError> {
    if frames.is_empty()
        || frames.len() > u16::MAX as usize
        || labels
            .values()
            .any(|frame| usize::from(*frame) >= frames.len())
        || frames.iter().any(|row| {
            row.start
                .checked_add(row.count)
                .is_none_or(|end| end as usize > tags.len())
        })
        || tags
            .iter()
            .enumerate()
            .any(|(index, tag)| tag.index() as usize != index)
    {
        return Err(EvalError::DataError("invalid timeline indices".into()));
    }
    Ok(())
}

pub(super) fn register_characters(
    tags: &[IrTag],
    scene: &Scene,
    registry: &mut BTreeMap<u16, Character>,
) -> Result<(), EvalError> {
    for tag in tags {
        match tag {
            IrTag::Shape { shape_id, .. } => {
                if registry.contains_key(shape_id) {
                    return Err(EvalError::DataError(format!(
                        "duplicate character {shape_id}"
                    )));
                }
                let geo = scene
                    .shapes
                    .get(&shape_id.to_string())
                    .ok_or(EvalError::ShapeMissing(*shape_id))?;
                let bbox = geo.bounds.ok_or_else(|| {
                    EvalError::DataError(format!("shape {shape_id} has no bounds"))
                })?;
                registry.insert(
                    *shape_id,
                    Character::Shape {
                        shape_id: *shape_id,
                        bbox,
                    },
                );
            }
            IrTag::DefineSprite {
                sprite_id,
                frames,
                labels,
                tags: sub,
                ..
            } => {
                // Empty movie clips occur in result and tutorial layouts. They
                // remain addressable. The AFP player skips their frame rows and
                // treats lengths below two as static (/ ).
                if !(frames.is_empty() && sub.is_empty() && labels.is_empty()) {
                    validate_timeline(frames, sub, labels)?;
                }
                register_characters(sub, scene, registry)?;
                if registry.contains_key(sprite_id) {
                    return Err(EvalError::DataError(format!(
                        "duplicate character {sprite_id}"
                    )));
                }
                let anchor = sprite_anchor(sub, frames, registry);
                registry.insert(
                    *sprite_id,
                    Character::Sprite {
                        sprite_id: *sprite_id,
                        frames: Rc::new(frames.clone()),
                        labels: Rc::new(labels.clone()),
                        tags: Rc::new(sub.clone()),
                        anchor,
                    },
                );
            }
            IrTag::PlaceObject(place) => {
                if let Some(id) = place.source_tag_id {
                    if !registry.contains_key(&id) {
                        return Err(EvalError::UnknownCharacter(id));
                    }
                }
                if place.unhandled_flags != 0
                    || (place.matrix_parts.matrix3d && place.basis3d.is_none())
                {
                    return Err(EvalError::DataError("unsupported placement flags".into()));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Centre of the first-frame content bounding box, recursive over nested sprites.
/// Mirrors the data-verified rule: a sprite's anchor is the centre of its frame-0 content
/// bounds, where each child's contribution is its own bbox transformed by its placement
/// matrix around the child's centre pivot.
fn sprite_anchor(
    tags: &[IrTag],
    frames: &[FrameRow],
    registry: &BTreeMap<u16, Character>,
) -> [f32; 2] {
    match character_bbox_sprite(tags, frames, registry, 0) {
        Some(bb) => [(bb[0] + bb[1]) / 2.0, (bb[2] + bb[3]) / 2.0],
        None => [0.0, 0.0],
    }
}

/// Content bounding box of a character in its own local space. Sprites recurse through their
/// frame-0 placement records (updates applied in order, removals honoured); shapes use the geo
/// bounds. `depth` guards reference cycles (none exist in the corpus, but data is data).
fn character_bbox(
    ch: &Character,
    registry: &BTreeMap<u16, Character>,
    depth: u32,
) -> Option<[f32; 4]> {
    match ch {
        Character::Shape { bbox, .. } => Some(*bbox),
        Character::Sprite { tags, frames, .. } => {
            if depth > 8 {
                return None;
            }
            character_bbox_sprite(tags, frames, registry, depth + 1)
        }
        Character::Dummy => None,
    }
}

fn character_bbox_sprite(
    tags: &[IrTag],
    frames: &[FrameRow],
    registry: &BTreeMap<u16, Character>,
    depth: u32,
) -> Option<[f32; 4]> {
    if frames.is_empty() {
        return None;
    }
    let row = frames[0];
    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut any = false;
    // Frame-0 display list with update/remove semantics, in tag order.
    let mut placed: Vec<(u16, u16, u16, Matrix)> = Vec::new(); // (object_id, depth, src, matrix)
    for idx in row.start..row.start.saturating_add(row.count) {
        let Some(tag) = tags.iter().find(|t| t.index() == idx) else {
            continue;
        };
        match tag {
            IrTag::PlaceObject(place) => {
                let m = Matrix {
                    a: place.transform.a,
                    b: place.transform.b,
                    c: place.transform.c,
                    d: place.transform.d,
                    tx: place.transform.tx,
                    ty: place.transform.ty,
                    ..Matrix::IDENTITY
                };
                if let Some(src) = place.source_tag_id {
                    if place.update {
                        if let Some(rec) = placed
                            .iter_mut()
                            .rev()
                            .find(|r| r.0 == place.object_id && r.1 == place.depth)
                        {
                            rec.2 = src;
                            rec.3 = m;
                        } else {
                            placed.push((place.object_id, place.depth, src, m));
                        }
                    } else {
                        placed.push((place.object_id, place.depth, src, m));
                    }
                } else if place.update {
                    if let Some(rec) = placed
                        .iter_mut()
                        .rev()
                        .find(|r| r.0 == place.object_id && r.1 == place.depth)
                    {
                        rec.3 = m;
                    }
                }
            }
            IrTag::RemoveObject {
                object_id, depth, ..
            } => {
                if *object_id == 0 {
                    if let Some(pos) = placed.iter().rposition(|r| r.1 == *depth) {
                        placed.remove(pos);
                    }
                } else {
                    placed.retain(|r| !(r.0 == *object_id && r.1 == *depth));
                }
            }
            _ => {}
        }
    }
    for (_, _, src, m) in &placed {
        let Some(ch) = registry.get(src) else {
            continue;
        };
        let Some(bb) = character_bbox(ch, registry, depth) else {
            continue;
        };
        // The translation targets the child's bbox centre: shift content so the centre is at
        // the origin, then apply the placement matrix.
        let cx = (bb[0] + bb[1]) / 2.0;
        let cy = (bb[2] + bb[3]) / 2.0;
        for &(px, py) in &[
            (bb[0], bb[2]),
            (bb[1], bb[2]),
            (bb[0], bb[3]),
            (bb[1], bb[3]),
        ] {
            let (wx, wy) = m.apply(px - cx, py - cy);
            min_x = min_x.min(wx);
            max_x = max_x.max(wx);
            min_y = min_y.min(wy);
            max_y = max_y.max(wy);
            any = true;
        }
    }
    if !any {
        return None;
    }
    Some([min_x, max_x, min_y, max_y])
}
