use super::*;

fn chart_with(bpm: f64, note: serde_json::Value) -> rbchart::Chart {
    let chart = serde_json::json!({
        "header": 1179009618u32,
        "type": 20,
        "startbpm": bpm,
        "length": 6000,
        "numnotes": 1,
        "numbpmchanges": 0,
        "numgeneratednotes": 1,
        "numsopoints": 0,
        "notes": [note],
        "bpmchanges": [],
        "sopoints": []
    });
    rbchart::Chart::from_json(&chart.to_string()).unwrap()
}

fn note_json(istop: u8, position: i16) -> serde_json::Value {
    serde_json::json!({
        "starttime": 0,
        "flytime": 2300,
        "id": 0,
        "source": -1,
        "numreflectnotes": 0,
        "reflectnotes": [],
        "numalsoreflectednotes": 0,
        "side": 0,
        "istop": istop,
        "type": 0,
        "lolength": 0,
        "position": position,
        "isset": 0,
        "magicnumber": 16,
        "chainlastid": -1,
        "chainnextid": -1,
        "chainid": 0,
        "chaindeltatime": 0
    })
}

fn dual_frames(chart: rbchart::Chart, judge_area_percent: u16) -> (LocalSoundFrames, i32) {
    let options = Options {
        player_side: 2,
        show_opponent: true,
        mode: Mode::Game,
        judge_area_percent,
        ..Options::default()
    };
    let playback = Playback::new(chart, options).unwrap();
    assert_eq!(playback.runtime().note(0).route_side, 0);
    let arrival = playback.runtime().note(0).arrival();
    (LocalSoundFrames::collect(&playback).unwrap(), arrival)
}

#[test]
fn dual_upper_half_lanes_mirror_the_bottom_touch_window() {
    let (frames, arrival) = dual_frames(chart_with(120.0, note_json(0, 3)), 100);
    assert_eq!(arrival, 138);
    assert!(frames.has_pair(arrival - 22));
    assert!(frames.has_pair(arrival + 19));
    assert!(!frames.has_pair(arrival - 23));
    assert!(!frames.has_pair(arrival + 20));
}

#[test]
fn dual_upper_half_top_objects_use_the_half_height_window() {
    let (frames, arrival) = dual_frames(chart_with(120.0, note_json(1, 0)), 100);
    assert_eq!(arrival, 138);
    assert!(frames.has_pair(arrival - 23));
    assert!(frames.has_pair(arrival + 23));
    assert!(!frames.has_pair(arrival - 24));
    assert!(!frames.has_pair(arrival + 24));
}

#[test]
fn top_guard_window_scales_with_the_judge_area() {
    let (frames, arrival) = dual_frames(chart_with(120.0, note_json(1, 0)), 150);
    assert_eq!(arrival, 138);
    assert!(frames.has_pair(arrival - 32));
    assert!(frames.has_pair(arrival + 32));
    assert!(!frames.has_pair(arrival - 33));
    assert!(!frames.has_pair(arrival + 33));
}
