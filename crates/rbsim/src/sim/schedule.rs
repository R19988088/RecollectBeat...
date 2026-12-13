//! Internal schedule for automatic note judgements.
//!
//! The simulation keeps opponent and AutoPlay hits pending until their target frame. Keeping the
//! queue operations here makes the frame-processing order explicit and prevents callers from
//! depending on the storage representation.

use crate::judge::Grade;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScheduledJudgement {
    pub(super) frame: i32,
    pub(super) note_index: usize,
    pub(super) grade: Grade,
}

#[derive(Debug, Default)]
pub(super) struct JudgementSchedule {
    entries: Vec<ScheduledJudgement>,
    due: Vec<ScheduledJudgement>,
    next_frame: Option<i32>,
}

impl JudgementSchedule {
    pub(super) fn push(&mut self, frame: i32, note_index: usize, grade: Grade) {
        self.next_frame = Some(self.next_frame.map_or(frame, |next| next.min(frame)));
        self.entries.push(ScheduledJudgement {
            frame,
            note_index,
            grade,
        });
    }

    /// Remove the current frame's entries and discard entries that are already late.
    pub(super) fn take_for_frame(&mut self, frame: i32) -> Vec<ScheduledJudgement> {
        if self.next_frame.is_none_or(|next| next > frame) {
            return Vec::new();
        }
        self.next_frame = None;
        self.entries.retain(|entry| {
            if entry.frame == frame {
                self.due.push(*entry);
            }
            if entry.frame <= frame {
                return false;
            }
            self.next_frame = Some(
                self.next_frame
                    .map_or(entry.frame, |next| next.min(entry.frame)),
            );
            true
        });
        if self.due.is_empty() {
            Vec::new()
        } else {
            std::mem::take(&mut self.due)
        }
    }

    pub(super) fn pending_len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn finish_frame(&mut self, mut due: Vec<ScheduledJudgement>, carried: usize) {
        if self.entries.len() > carried {
            self.entries.rotate_left(carried);
        }
        due.clear();
        self.due = due;
    }

    pub(super) fn cancel_note(&mut self, note_index: usize) {
        self.entries.retain(|entry| entry.note_index != note_index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_processing_preserves_due_order_and_new_entries() {
        let mut schedule = JudgementSchedule::default();
        schedule.push(3, 10, Grade::Just);
        schedule.push(4, 11, Grade::Great);

        let frame = schedule.take_for_frame(3);
        assert_eq!(frame[0].note_index, 10);

        let carried = schedule.pending_len();
        schedule.push(4, 12, Grade::Good);
        schedule.push(4, 13, Grade::Good);
        schedule.finish_frame(frame, carried);

        let next = schedule.take_for_frame(4);
        assert_eq!(
            next.iter()
                .map(|event| event.note_index)
                .collect::<Vec<_>>(),
            [12, 13, 11]
        );
        assert!(schedule.take_for_frame(5).is_empty());
    }

    #[test]
    fn cancellation_removes_all_entries_for_a_note() {
        let mut schedule = JudgementSchedule::default();
        schedule.push(3, 10, Grade::Just);
        schedule.push(4, 10, Grade::Great);
        schedule.push(5, 11, Grade::Good);
        schedule.cancel_note(10);

        let frame = schedule.take_for_frame(5);
        assert_eq!(frame[0].note_index, 11);
        assert!(schedule.entries.is_empty());
    }

    #[test]
    fn entries_older_than_the_current_frame_are_discarded() {
        let mut schedule = JudgementSchedule::default();
        schedule.push(2, 10, Grade::Just);
        schedule.push(4, 11, Grade::Great);

        let frame = schedule.take_for_frame(3);
        assert!(frame.is_empty());
        assert_eq!(schedule.entries[0].note_index, 11);
    }
}
