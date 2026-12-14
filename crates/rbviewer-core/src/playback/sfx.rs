//! Chart-aware one-shot sound eligibility.
//!
//! Manual play has local touch feedback and a perfectly timed CPU rival. When both chart halves
//! have an object at the same arrival, the rival attack lands next to the player's early or late
//! touch and reads as a flam. The rival's voice yields to any local sound near the same nominal
//! logic frame; opponent-only objects keep their voice. AutoPlay has no local touch conflict, so
//! both halves remain audible.

use std::collections::BTreeSet;

use rbsim::{EventKind, JudgementEvent};

use super::{Mode, Playback};

/// Chart arrivals can round to adjacent logic frames. Pairing allows this many steps around the
/// nominal local arrival, matching the Android session's chart-aware sound policy.
pub const RIVAL_PAIR_WINDOW_STEPS: i32 = 2;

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

#[cfg(test)]
mod tests {
    use rbsim::{EventKind, Grade, JudgementEvent};

    use super::SfxGate;
    use crate::playback::{Mode, Options, Playback};

    fn chart(local: bool, rival: bool) -> String {
        let note = |id: u8, side: u8, position: i16| {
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
        };
        let mut notes = Vec::new();
        if local {
            notes.push(note(0, 0, 3));
        }
        if rival {
            notes.push(note(notes.len() as u8, 1, 4));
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
}
