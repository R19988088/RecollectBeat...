use rbviewer_core::{CaptureObs, Playback, SfxGate};
use serde_json::{json, Value};
use wasm_bindgen::prelude::JsValue;

use crate::app::js_error;

pub(crate) const PACKED_EVENTS_HEADER: usize = 2;
pub(crate) const PACKED_EVENT_STRIDE: usize = 8;
pub(crate) const PACKED_SFX_STRIDE: usize = 4;

pub(crate) fn to_json(value: &impl serde::Serialize) -> Result<String, JsValue> {
    serde_json::to_string(value).map_err(|error| js_error(error.to_string()))
}

#[derive(Clone, Copy)]
pub(crate) enum CaptureCoordinates {
    Pixel,
    Float,
}

impl CaptureCoordinates {
    fn pixels(self, row: &[f64; 7]) -> (i32, i32) {
        match self {
            CaptureCoordinates::Pixel => (row[2] as i32, row[3] as i32),
            CaptureCoordinates::Float => (row[2].round() as i32, row[3].round() as i32),
        }
    }
}

pub(crate) fn parse_capture_rows(
    observations_json: &str,
    coordinates: CaptureCoordinates,
) -> Result<Vec<CaptureObs>, JsValue> {
    let rows: Vec<[f64; 7]> = serde_json::from_str(observations_json)
        .map_err(|error| js_error(format!("invalid capture rows: {error}")))?;
    Ok(rows
        .iter()
        .map(|row| {
            let (x, y) = coordinates.pixels(row);
            CaptureObs {
                frame: row[0] as i32,
                note: row[1] as u32,
                x,
                y,
                ax: row[2] as f32,
                ay: row[3] as f32,
                c0m: row[4],
                counter: row[5] as i32,
                judged: row[6] != 0.0,
            }
        })
        .collect())
}

fn packed_event_kind(kind: &str) -> u8 {
    match kind {
        "hit" => 0,
        "head-miss" => 1,
        "tick-keep" => 2,
        "tick-miss" => 3,
        "tail-keep" => 4,
        "tail-miss" => 5,
        "point-keep" => 6,
        "point-miss" => 7,
        "auto-miss" => 8,
        _ => 0,
    }
}

pub(crate) fn events_json(
    playback: Option<&Playback>,
    sfx_gate: Option<&SfxGate>,
    since: u32,
) -> String {
    let Some(playback) = playback else {
        return json!({"total": 0, "events": []}).to_string();
    };
    let events = playback.judgement_events();
    let start = (since as usize).min(events.len());
    let rows: Vec<Value> = events[start..]
        .iter()
        .map(|event| {
            let audible = sfx_gate.is_none_or(|gate| gate.audible(playback, event));
            json!([
                event.frame,
                event.player,
                event.note_index,
                event.kind.as_str(),
                event.grade.index(),
                event.x,
                event.y,
                u8::from(audible),
            ])
        })
        .collect();
    json!({"total": events.len(), "events": rows}).to_string()
}

pub(crate) fn events_packed(
    playback: Option<&Playback>,
    sfx_gate: Option<&SfxGate>,
    since: u32,
) -> Vec<f64> {
    let Some(playback) = playback else {
        return vec![0.0, 0.0];
    };
    let events = playback.judgement_events();
    let start = (since as usize).min(events.len());
    let count = events.len() - start;
    let mut packed = Vec::with_capacity(PACKED_EVENTS_HEADER + count * PACKED_EVENT_STRIDE);
    packed.push(events.len() as f64);
    packed.push(count as f64);
    for event in &events[start..] {
        let audible = sfx_gate.is_none_or(|gate| gate.audible(playback, event));
        packed.push(f64::from(event.frame));
        packed.push(f64::from(event.player));
        packed.push(event.note_index as f64);
        packed.push(f64::from(packed_event_kind(event.kind.as_str())));
        packed.push(event.grade.index() as f64);
        packed.push(f64::from(event.x));
        packed.push(f64::from(event.y));
        packed.push(f64::from(u8::from(audible)));
    }
    packed
}
