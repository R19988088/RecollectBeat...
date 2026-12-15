use super::*;
use crate::judge::{judge_rect, OutlineShape, Rect};
use rbchart::{BpmChange, Chart, Note};

/// One tap: 1000 ms in, 1000 ms of flight, 120 BPM (arrival step 120).
fn tap(id: u16, side: u8, istop: u8, position: i16) -> Note {
    Note {
        starttime: 1000,
        flytime: 1000,
        id,
        source: -1,
        numreflectnotes: 0,
        reflectnotes: Vec::new(),
        numalsoreflectednotes: 0,
        side,
        istop,
        kind: 0,
        lolength: 0,
        position,
        isset: 0,
        magicnumber: 0x10,
        param36: 0,
        chainlastid: -1,
        chainnextid: -1,
        chainid: 0,
        chaindeltatime: 0,
    }
}

fn chart(notes: Vec<Note>) -> Chart {
    Chart {
        header: rbchart::HEADER_MAGIC,
        format_type: rbchart::FORMAT_VERSION_CURRENT,
        startbpm: 120.0,
        length: 60_000,
        numnotes: notes.len() as u32,
        numbpmchanges: 0,
        numgeneratednotes: notes.len() as u32,
        numsopoints: 0,
        notes,
        bpmchanges: Vec::<BpmChange>::new(),
        sopoints: Vec::new(),
    }
}

#[test]
fn judge_zones_are_the_rectangles_of_taps_on_their_arrival_step() {
    // Product extension: a zone is the rectangle the judgement uses while the object is
    // where the player aims. One local tap per lane and per TOP ring, plus an opponent tap
    // that must not add a zone. Long notes are left out on purpose: their head is judged a
    // flight step above the line, in a rectangle of their own size.
    let mut notes: Vec<Note> = (0..7i16).map(|lane| tap(lane as u16, 0, 0, lane)).collect();
    notes.extend((0..3i16).map(|slot| tap(7 + slot as u16, 0, 1, slot)));
    notes.push(tap(10, 1, 0, 0));
    let mut sim = Sim::new(
        crate::Runtime::build(&chart(notes), 1, 0).expect("synthetic chart is valid"),
        -10,
        Box::new(crate::sim::OnTimeOpponent),
    );
    // The simulation starts at BASIC, which has no centre ring; HARD has all three.
    assert_eq!(sim.judge_zones().len(), 7 + 2);
    sim.set_difficulty(rbchart::Difficulty::Hard);
    let zones = sim.judge_zones();
    assert_eq!(
        zones.len(),
        7 + 3,
        "seven lanes and three rings, lower half only"
    );
    assert!(zones.iter().all(|zone| zone.route_side == 1));

    let arrival = sim.runtime.note(0).arrival();
    while sim.frame() < arrival - 1 {
        sim.step(&[]).expect("valid runtime step");
    }
    let centre = |rect: Rect| ((rect.x0 + rect.x1) / 2, (rect.y0 + rect.y1) / 2);
    let mut checked = 0;
    for actor in sim.actors.iter().filter(|actor| actor.alive) {
        let note = sim.runtime.note(actor.note_index);
        if !note.is_local() {
            continue;
        }
        let target = note.target_point().expect("valid target slot");
        let zone = zones
            .iter()
            .find(|zone| zone.top == note.top && centre(zone.rect) == target)
            .unwrap_or_else(|| panic!("no zone at the arrival point {target:?}"));
        assert_eq!(
            judge_rect(
                note.kind,
                note.object_position(),
                note.t190,
                note.isset,
                actor.x,
                actor.y,
                note.geo.judge_line(note.route_side),
                sim.judge_area,
            ),
            Some(zone.rect),
            "note {} on its arrival step",
            note.index
        );
        checked += 1;
    }
    assert_eq!(checked, 10, "every lane and ring tap was compared");
}

#[test]
fn judge_zones_cover_the_halves_the_local_player_touches() {
    // Product extension: solo play touches the lower half whichever chart half it plays;
    // dual play touches both.
    let notes = || vec![tap(0, 0, 0, 3), tap(1, 1, 0, 3)];
    let zones = |player_side: u8| {
        Sim::new(
            crate::Runtime::build(&chart(notes()), 1, player_side)
                .expect("synthetic chart is valid"),
            -10,
            Box::new(crate::sim::OnTimeOpponent),
        )
        .judge_zones()
    };
    for player_side in [0, 1] {
        let zones = zones(player_side);
        assert_eq!(zones.len(), 7 + 2, "solo, chart half {player_side}");
        assert!(
            zones.iter().all(|zone| zone.route_side == 1),
            "solo zones stay on the lower half"
        );
    }
    let zones = zones(2);
    assert_eq!(zones.len(), 2 * (7 + 2), "dual play");
    assert_eq!(
        zones.iter().filter(|zone| zone.route_side == 0).count(),
        7 + 2
    );
}

#[test]
fn judge_outlines_cover_the_halves_the_local_player_touches() {
    // Product extension: the outlines cover the same halves as the zones. The simulation
    // starts at BASIC: seven lanes, two rings, five slides.
    let notes = || vec![tap(0, 0, 0, 3), tap(1, 1, 0, 3)];
    let outlines = |player_side: u8| {
        Sim::new(
            crate::Runtime::build(&chart(notes()), 1, player_side)
                .expect("synthetic chart is valid"),
            -10,
            Box::new(crate::sim::OnTimeOpponent),
        )
        .judge_outlines()
    };
    for player_side in [0, 1] {
        let outlines = outlines(player_side);
        assert_eq!(outlines.len(), 7 + 2 + 5, "solo, chart half {player_side}");
        assert!(
            outlines.iter().all(|outline| outline.route_side == 1),
            "solo outlines stay on the lower half"
        );
    }
    assert_eq!(outlines(2).len(), 2 * (7 + 2 + 5), "dual play");
}

#[test]
fn judge_outlines_are_what_presses_judge_top_long_notes_in() {
    // Product extension: a TOP long note on each of the three rings (HARD). It pins on its
    // ring one step after its head is due; from there its outline is its own box and a
    // press inside any corner hits, one pixel outside any edge misses.
    let press = |position: i16, percent: u16, x: i32, y: i32| {
        let mut head = tap(0, 0, 1, position);
        head.kind = 1;
        head.lolength = 1000;
        let runtime =
            crate::Runtime::build(&chart(vec![head]), 1, 0).expect("synthetic chart is valid");
        let arrival = runtime.note(0).arrival();
        let mut sim = Sim::new(runtime, -10, Box::new(crate::sim::OnTimeOpponent));
        sim.set_difficulty(rbchart::Difficulty::Hard);
        sim.set_judge_area(JudgeArea::from_percent(percent).expect("valid percent"));
        while sim.frame() < arrival {
            sim.step(&[]).expect("valid runtime step");
        }
        let target = sim
            .runtime()
            .note(0)
            .target_point()
            .expect("valid target slot");
        assert_eq!(
            (sim.actors()[0].x, sim.actors()[0].y),
            target,
            "a TOP long head pins on its ring"
        );
        let outline = sim
            .judge_outlines()
            .into_iter()
            .find(|outline| {
                outline.shape == OutlineShape::Long
                    && outline.top
                    && (outline.rect.x0 + outline.rect.x1) / 2 == target.0
            })
            .unwrap_or_else(|| panic!("no TOP long outline on {target:?}"));
        sim.step(&[Touch::new_press(x, y)])
            .expect("valid runtime step");
        let hit = sim
            .log()
            .events()
            .iter()
            .any(|event| event.note_index == 0 && event.kind == EventKind::Hit);
        (outline.rect, hit)
    };
    for percent in [50, 100, 150] {
        for position in 0..=2 {
            let (rect, _) = press(position, percent, 0, 0);
            let [x0, x1, y0, y1] = [rect.x0, rect.x1, rect.y0, rect.y1];
            let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
            for (x, y) in [(cx, cy), (x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
                assert!(
                    press(position, percent, x, y).1,
                    "TOP long position {position}, {percent} %: ({x}, {y}) hits"
                );
            }
            for (x, y) in [(x0 - 1, cy), (x1 + 1, cy), (cx, y0 - 1), (cx, y1 + 1)] {
                assert!(
                    !press(position, percent, x, y).1,
                    "TOP long position {position}, {percent} %: ({x}, {y}) is outside"
                );
            }
        }
    }
}
