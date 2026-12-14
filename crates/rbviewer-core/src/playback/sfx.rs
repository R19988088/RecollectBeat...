//! Chart-aware one-shot sound eligibility and automatic scheduling.
//!
//! Manual play has local touch feedback and a perfectly timed CPU rival. When both chart halves
//! have an object at the same arrival, the rival attack lands next to the player's early or late
//! touch and reads as a flam. The rival's voice yields to any local sound near the same nominal
//! logic frame; opponent-only objects keep their voice. AutoPlay has no local touch conflict, so
//! both halves remain audible.
//!
//! Automatic voices (the rival in manual play, both halves in AutoPlay) are decided at chart-load
//! time by a deterministic AutoPlay run. The browser can therefore schedule `AudioBufferSource`
//! start times ahead of the render loop instead of waiting for a frame to poll the judgement log.

use std::collections::{BTreeSet, HashSet};

use rbsim::{EventKind, JudgementEvent, Sim};

use super::{Mode, Playback};

/// Chart arrivals can round to adjacent logic frames. Pairing allows this many steps around the
/// nominal local arrival, matching the Android session's chart-aware sound policy.
pub const RIVAL_PAIR_WINDOW_STEPS: i32 = 2;

/// One automatic one-shot in the WebAudio pre-schedule.
///
/// `frame` is the judgement frame in the 60 Hz chart clock. `key` uses the browser sound-key
/// order: 0 JUST, 1 GREAT, 2 GOOD, 3 long end. `hit` selects the rival sample for player 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AutomaticSfx {
    pub frame: i32,
    pub player: u8,
    pub key: u8,
    pub hit: bool,
}

impl AutomaticSfx {
    /// Identity of the voice the browser actually starts. A rival head uses the family's
    /// dedicated rival sample; every other event uses its graded key. Collapsing matching
    /// voices matches the live event path's per-frame dedupe.
    fn voice(self) -> (i32, u8, u8, bool) {
        (
            self.frame,
            self.player,
            self.key,
            self.hit && self.player == 1,
        )
    }
}

/// Per-run lookup for rival one-shots that must yield to local chart objects.
#[derive(Debug, Clone, Default)]
pub struct SfxGate {
    local_frames: BTreeSet<i32>,
}

impl SfxGate {
    /// Build the gate for manual play only. AutoPlay and Preview return `None`, so every event is
    /// audible.
    pub fn from_playback(playback: &Playback) -> Option<Self> {
        if playback.options().mode != Mode::Game {
            return None;
        }
        let mut local_frames = BTreeSet::new();
        for note in playback.runtime().notes() {
            if !note.is_local() {
                continue;
            }
            local_frames.insert(note.arrival());
            for point in &note.switch_points {
                local_frames.insert(note.arrival() + *point);
            }
        }
        Some(Self { local_frames })
    }

    /// Whether this judgement event should request its one-shot sound.
    ///
    /// Local events always sound. A rival head hit is compared by the note's nominal arrival, not
    /// the actor's scheduled frame, because short-flight actors clamp their countdown and would
    /// otherwise escape the pairing window. Rival switch points use their event frame.
    pub fn audible(&self, playback: &Playback, event: &JudgementEvent) -> bool {
        if event.player == 0 {
            return true;
        }
        let frame = match event.kind {
            EventKind::Hit => playback
                .runtime()
                .notes()
                .get(event.note_index)
                .map_or(event.frame, |note| note.arrival()),
            EventKind::PointKeep => event.frame,
            _ => return true,
        };
        !self
            .local_frames
            .range(
                frame.saturating_sub(RIVAL_PAIR_WINDOW_STEPS)
                    ..=frame.saturating_add(RIVAL_PAIR_WINDOW_STEPS),
            )
            .next()
            .is_some()
    }
}

/// Build the one-shot schedule for every voice the chart itself controls.
///
/// A detached AutoPlay run produces exactly the same automatic judgement frames as the on-time
/// rival in manual play. AutoPlay keeps both halves; manual play keeps only rival events that
/// [`SfxGate`] does not mute, so local touch feedback remains the only local one-shot source.
pub fn automatic_sfx_schedule(playback: &Playback) -> Vec<AutomaticSfx> {
    let mode = playback.options().mode;
    if mode == Mode::Preview {
        return Vec::new();
    }
    let gate = SfxGate::from_playback(playback);
    let mut sim = Sim::new_autoplay(playback.runtime().clone(), playback.first_frame());
    let mut schedule = Vec::new();
    let mut seen = HashSet::new();
    let mut previous = 0;
    while sim.frame() < playback.end_frame() {
        sim.step(&[]);
        sim.compact_dead_actors();
        for event in &sim.log().events()[previous..] {
            let Some((key, hit)) = automatic_key(event) else {
                continue;
            };
            if mode == Mode::Game {
                if event.player == 0 {
                    continue;
                }
                if gate
                    .as_ref()
                    .is_some_and(|gate| !gate.audible(playback, event))
                {
                    continue;
                }
            }
            let entry = AutomaticSfx {
                frame: event.frame,
                player: event.player,
                key,
                hit,
            };
            if seen.insert(entry.voice()) {
                schedule.push(entry);
            }
        }
        previous = sim.log().events().len();
    }
    schedule
}

fn automatic_key(event: &JudgementEvent) -> Option<(u8, bool)> {
    match event.kind {
        EventKind::Hit => Some((event.grade.index() as u8, true)),
        EventKind::PointKeep => Some((0, false)),
        // The rival half never plays long-note voices. Manual local tails are handled by the
        // live touch path; AutoPlay keeps only the local half's long_end in this schedule.
        EventKind::TailKeep if event.player == 0 => Some((3, false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use rbsim::{EventKind, Grade, JudgementEvent, OnTimeOpponent, Sim};

    use super::{automatic_key, automatic_sfx_schedule, AutomaticSfx, SfxGate};
    use crate::playback::{Mode, Options, Playback};

    fn tap(id: u8, side: u8, position: i16) -> serde_json::Value {
        serde_json::json!({
            "starttime": 0,
            "flytime": 2300,
            "id": id,
            "source": -1,
            "numreflectnotes": 0,
            "reflectnotes": [],
            "numalsoreflectednotes": 0,
            "side": side,
            "istop": 0,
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

    fn chart(local: bool, rival: bool) -> String {
        let mut notes = Vec::new();
        if local {
            notes.push(tap(0, 0, 3));
        }
        if rival {
            notes.push(tap(notes.len() as u8, 1, 4));
        }
        serde_json::json!({
            "header": 1179009618,
            "type": 20,
            "startbpm": 120.0,
            "length": 6000,
            "numnotes": notes.len(),
            "numbpmchanges": 0,
            "numgeneratednotes": notes.len(),
            "numsopoints": 0,
            "notes": notes,
            "bpmchanges": [],
            "sopoints": []
        })
        .to_string()
    }

    fn playback(text: &str, mode: Mode) -> Playback {
        Playback::from_json(
            text,
            Options {
                mode,
                ..Options::default()
            },
        )
        .unwrap()
    }

    fn one_shots(
        sim: &mut Sim,
        end_frame: i32,
        mode: Mode,
        playback: &Playback,
        gate: Option<&SfxGate>,
    ) -> Vec<AutomaticSfx> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        let mut previous = 0;
        while sim.frame() < end_frame {
            sim.step(&[]);
            sim.compact_dead_actors();
            for event in &sim.log().events()[previous..] {
                let Some((key, hit)) = automatic_key(event) else {
                    continue;
                };
                if mode == Mode::Game
                    && (event.player == 0
                        || gate.is_some_and(|gate| !gate.audible(playback, event)))
                {
                    continue;
                }
                let entry = AutomaticSfx {
                    frame: event.frame,
                    player: event.player,
                    key,
                    hit,
                };
                if seen.insert(entry.voice()) {
                    out.push(entry);
                }
            }
            previous = sim.log().events().len();
        }
        out
    }

    fn event(playback: &Playback, note_index: usize, frame: i32) -> JudgementEvent {
        let note = playback.runtime().note(note_index);
        JudgementEvent {
            frame,
            player: note.player_index() as u8,
            note_index,
            note_id: note.id,
            kind: EventKind::Hit,
            grade: Grade::Just,
            c0: 0,
            x: 0,
            y: 0,
            impact_position: (0, 0),
        }
    }

    #[test]
    fn manual_rival_yields_to_a_local_object_in_another_lane() {
        let playback = playback(&chart(true, true), Mode::Game);
        let gate = SfxGate::from_playback(&playback).unwrap();
        let rival = playback
            .runtime()
            .notes()
            .iter()
            .position(|note| !note.is_local())
            .unwrap();
        let local = playback
            .runtime()
            .notes()
            .iter()
            .position(|note| note.is_local())
            .unwrap();
        let rival_arrival = playback.runtime().note(rival).arrival();
        assert!(!gate.audible(&playback, &event(&playback, rival, rival_arrival)));
        assert!(gate.audible(&playback, &event(&playback, local, rival_arrival)));
    }

    #[test]
    fn manual_rival_keeps_its_voice_without_a_local_counterpart() {
        let playback = playback(&chart(false, true), Mode::Game);
        let gate = SfxGate::from_playback(&playback).unwrap();
        let rival = playback
            .runtime()
            .notes()
            .iter()
            .position(|note| !note.is_local())
            .unwrap();
        let arrival = playback.runtime().note(rival).arrival();
        assert!(gate.audible(&playback, &event(&playback, rival, arrival)));
    }

    #[test]
    fn pairing_window_covers_adjacent_rounding_but_not_independent_hits() {
        let playback = playback(&chart(true, true), Mode::Game);
        let gate = SfxGate::from_playback(&playback).unwrap();
        let rival = playback
            .runtime()
            .notes()
            .iter()
            .position(|note| !note.is_local())
            .unwrap();
        let arrival = playback.runtime().note(rival).arrival();
        let at = |frame| {
            let mut event = event(&playback, rival, frame);
            event.kind = EventKind::PointKeep;
            event
        };
        assert!(!gate.audible(&playback, &at(arrival - 2)));
        assert!(!gate.audible(&playback, &at(arrival + 2)));
        assert!(gate.audible(&playback, &at(arrival + 3)));
    }

    #[test]
    fn autoplay_keeps_both_halves() {
        let playback = playback(&chart(true, true), Mode::Auto);
        assert!(SfxGate::from_playback(&playback).is_none());
    }

    #[test]
    fn autoplay_schedule_contains_both_sides_and_dedupes_a_frame_group() {
        let both = playback(&chart(true, true), Mode::Auto);
        let schedule = automatic_sfx_schedule(&both);
        assert_eq!(schedule.len(), 2);
        assert_eq!(schedule[0].player, 0);
        assert_eq!(schedule[1].player, 1);
        assert!(schedule.iter().all(|event| event.key == 0 && event.hit));

        let doubled = playback(
            &serde_json::json!({
                "header": 1179009618,
                "type": 20,
                "startbpm": 120.0,
                "length": 6000,
                "numnotes": 2,
                "numbpmchanges": 0,
                "numgeneratednotes": 2,
                "numsopoints": 0,
                "notes": [
                    tap(0, 0, 3),
                    tap(1, 0, 4),
                ],
                "bpmchanges": [],
                "sopoints": []
            })
            .to_string(),
            Mode::Auto,
        );
        assert_eq!(automatic_sfx_schedule(&doubled).len(), 1);
    }

    #[test]
    fn a_local_hit_and_point_on_one_frame_share_the_same_voice() {
        let hit = AutomaticSfx {
            frame: 120,
            player: 0,
            key: 0,
            hit: true,
        };
        let point = AutomaticSfx { hit: false, ..hit };
        assert_eq!(hit.voice(), point.voice());

        let rival_hit = AutomaticSfx { player: 1, ..hit };
        let rival_point = AutomaticSfx { player: 1, ..point };
        assert_ne!(rival_hit.voice(), rival_point.voice());
    }

    #[test]
    fn manual_schedule_keeps_only_unpaired_rival_heads() {
        let paired = playback(&chart(true, true), Mode::Game);
        assert!(automatic_sfx_schedule(&paired).is_empty());

        let independent = playback(&chart(false, true), Mode::Game);
        let schedule = automatic_sfx_schedule(&independent);
        assert_eq!(schedule.len(), 1);
        assert_eq!(schedule[0].player, 1);
        assert!(schedule[0].hit);

        let local_only = playback(&chart(true, false), Mode::Game);
        assert!(automatic_sfx_schedule(&local_only).is_empty());

        let preview = playback(&chart(true, true), Mode::Preview);
        assert!(automatic_sfx_schedule(&preview).is_empty());
    }

    #[test]
    fn autoplay_schedules_only_the_local_long_tail() {
        let mut long_tap = tap(0, 0, 3);
        long_tap["type"] = serde_json::json!(1);
        long_tap["lolength"] = serde_json::json!(500);
        let mut rival_long = tap(1, 1, 4);
        rival_long["type"] = serde_json::json!(1);
        rival_long["lolength"] = serde_json::json!(500);
        let text = serde_json::json!({
            "header": 1179009618,
            "type": 20,
            "startbpm": 120.0,
            "length": 6000,
            "numnotes": 2,
            "numbpmchanges": 0,
            "numgeneratednotes": 2,
            "numsopoints": 0,
            "notes": [long_tap, rival_long],
            "bpmchanges": [],
            "sopoints": []
        })
        .to_string();
        let schedule = automatic_sfx_schedule(&playback(&text, Mode::Auto));
        assert!(schedule
            .iter()
            .any(|event| event.player == 0 && event.key == 3));
        assert!(!schedule
            .iter()
            .any(|event| event.player == 1 && event.key == 3));
    }

    #[test]
    fn schedules_match_full_deterministic_runs() {
        let text = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../viewer/tests/fixtures/synthetic.json"
        ));

        let manual = playback(text, Mode::Game);
        let gate = SfxGate::from_playback(&manual).unwrap();
        let mut manual_sim = Sim::new(
            manual.runtime().clone(),
            manual.first_frame(),
            Box::new(OnTimeOpponent),
        );
        assert_eq!(
            automatic_sfx_schedule(&manual),
            one_shots(
                &mut manual_sim,
                manual.end_frame(),
                Mode::Game,
                &manual,
                Some(&gate),
            ),
        );

        let auto = playback(text, Mode::Auto);
        let mut auto_sim = Sim::new_autoplay(auto.runtime().clone(), auto.first_frame());
        let auto_schedule = automatic_sfx_schedule(&auto);
        assert!(auto_schedule.iter().any(|event| event.hit));
        assert!(auto_schedule
            .iter()
            .any(|event| !event.hit && event.key == 0));
        assert!(auto_schedule
            .iter()
            .any(|event| !event.hit && event.key == 3));
        assert_eq!(
            auto_schedule,
            one_shots(&mut auto_sim, auto.end_frame(), Mode::Auto, &auto, None,),
        );
    }
}
