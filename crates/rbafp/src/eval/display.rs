use super::{Character, ClipInstance, Matrix, PlacedKind, PlacedObject};
use std::collections::BTreeMap;

/// Flattened leaf for the renderer: one shape instance in world space.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayLeaf {
    pub movie_name: Option<String>,
    pub object_id: u16,
    pub depth: u16,
    pub shape_id: u16,
    pub world: Matrix,
    pub mult_color: [f32; 4],
    pub add_color: [f32; 4],
    pub blend: u8,
    pub masks: Vec<[(f32, f32); 4]>,
}

/// Flatten a clip tree to leaf shapes with composed world matrices. The centre-pivot anchor is
/// folded in exactly once here: content is shifted so the character bbox centre sits at the
/// local origin before the placement matrix applies.
pub fn flatten(
    clip: &ClipInstance,
    registry: &BTreeMap<u16, Character>,
    parent: Matrix,
    out: &mut Vec<DisplayLeaf>,
    shape_bboxes: &dyn Fn(u16) -> Option<[f32; 4]>,
) {
    flatten_colored(
        clip,
        registry,
        parent,
        out,
        shape_bboxes,
        [1.0; 4],
        [0.0; 4],
        0,
        &[],
        None,
    );
}

#[allow(
    clippy::too_many_arguments,
    reason = "Parent visual state is passed independently through the clip tree."
)]
fn flatten_colored(
    clip: &ClipInstance,
    registry: &BTreeMap<u16, Character>,
    parent: Matrix,
    out: &mut Vec<DisplayLeaf>,
    shape_bboxes: &dyn Fn(u16) -> Option<[f32; 4]>,
    parent_mult: [f32; 4],
    parent_add: [f32; 4],
    parent_blend: u8,
    inherited_masks: &[[(f32, f32); 4]],
    parent_name: Option<&str>,
) {
    let mut masks = inherited_masks.to_vec();
    if let Some(rect) = clip.properties.rect_mask {
        masks.push(mask_points(parent, rect));
    }
    let mut ordered: Vec<&PlacedObject> = clip.placed.iter().collect();
    ordered.sort_by_key(|obj| obj.depth);
    for obj in ordered {
        if !obj.visible {
            continue;
        }
        let movie_name = obj.movie_name.as_deref().or(parent_name);
        let mult_color =
            std::array::from_fn(|channel| parent_mult[channel] * obj.mult_color[channel]);
        let add_color = std::array::from_fn(|channel| {
            parent_mult[channel] * obj.add_color[channel] + parent_add[channel]
        });
        //, libafp : a non-normal parent overrides the child.
        let blend = if parent_blend != 0 || obj.blend <= 2 {
            parent_blend
        } else {
            obj.blend
        };
        let origin = obj
            .rotation_origin
            .as_deref()
            .and_then(|coords| coords.first_chunk::<2>())
            .copied();
        let matrix = clip.placement_matrix(obj);
        match &obj.kind {
            PlacedKind::Shape { shape_id } => {
                let Some(bbox) = shape_bboxes(*shape_id) else {
                    continue;
                };
                let anchor =
                    origin.unwrap_or([(bbox[0] + bbox[1]) / 2.0, (bbox[2] + bbox[3]) / 2.0]);
                let local = matrix.multiply(Matrix {
                    tx: -anchor[0],
                    ty: -anchor[1],
                    ..Matrix::IDENTITY
                });
                out.push(DisplayLeaf {
                    movie_name: movie_name.map(str::to_owned),
                    object_id: obj.object_id,
                    depth: obj.depth,
                    shape_id: *shape_id,
                    world: parent.multiply(local),
                    mult_color,
                    add_color,
                    blend,
                    masks: {
                        let mut masks = masks.clone();
                        if let Some(rect) = obj.properties.rect_mask {
                            masks.push(mask_points(parent.multiply(local), rect));
                        }
                        masks
                    },
                });
            }
            PlacedKind::Clip(child) => {
                // The placement translation targets the sprite's frame-0 content centre, so the
                // child content shifts by the sprite anchor before the placement matrix applies.
                let anchor = origin.unwrap_or_else(|| registry[&obj.character_id].anchor());
                let local = matrix.multiply(Matrix {
                    tx: -anchor[0],
                    ty: -anchor[1],
                    ..Matrix::IDENTITY
                });
                let world = parent.multiply(local);
                flatten_colored(
                    child,
                    registry,
                    world,
                    out,
                    shape_bboxes,
                    mult_color,
                    add_color,
                    blend,
                    &masks,
                    movie_name,
                );
            }
            PlacedKind::Dummy => {}
        }
    }
}

fn mask_points(world: Matrix, [left, right, top, bottom]: [f32; 4]) -> [(f32, f32); 4] {
    [(left, top), (right, top), (right, bottom), (left, bottom)].map(|(x, y)| world.apply(x, y))
}
