//! Six Just Reflec actors. Stopping a flight leaves its particles running.

use crate::scene::{is_red_chart_side, ReflecFlight, ReflecParticle};
use rbsim::{Actor, Rng, Runtime};

#[derive(Default)]
struct Slot {
    note: Option<usize>,
    flight: Option<ReflecFlight>,
    particles: Vec<ReflecParticle>,
    cadence: u8,
}

#[derive(Default)]
pub(super) struct ReflecPool {
    slots: [Slot; 6],
    random: Option<Rng>,
}

impl ReflecPool {
    pub fn claim(&mut self, frame: i32, actor: &Actor) {
        if actor.reflec_frame != Some(frame) {
            return;
        }
        if let Some(slot) = self
            .slots
            .iter_mut()
            .find(|s| s.note.is_none() && s.particles.is_empty())
        {
            slot.note = Some(actor.note_index);
        }
    }

    pub fn finish(&mut self, frame: i32, actors: &[Actor], runtime: &Runtime) {
        for slot in &mut self.slots {
            // Particle updates precede the flight update. Alpha starts at 80% and
            // falls by three percentage points per step (/).
            slot.particles.retain(|p| frame - p.start < 27);
        }
        if self.slots.iter().all(|slot| slot.note.is_none()) {
            return;
        }

        let mut actor_indices = [None; 6];
        for (actor_index, actor) in actors.iter().enumerate() {
            if !actor.alive || actor.head_done {
                continue;
            }
            for (slot_index, slot) in self.slots.iter().enumerate() {
                if slot.note == Some(actor.note_index) && actor_indices[slot_index].is_none() {
                    actor_indices[slot_index] = Some(actor_index);
                }
            }
        }

        for (slot_index, slot) in self.slots.iter_mut().enumerate() {
            let Some(note_index) = slot.note else {
                continue;
            };
            let Some(actor) = actor_indices[slot_index].map(|index| &actors[index]) else {
                slot.note = None;
                slot.flight = None;
                continue;
            };
            let note = runtime.note(note_index);
            let (vx, vy) = actor.velocity();
            let red = is_red_chart_side(note.side);
            let Some(reflec_frame) = actor.reflec_frame else {
                slot.note = None;
                slot.flight = None;
                continue;
            };
            slot.flight = Some(ReflecFlight {
                x: actor.x,
                y: actor.y,
                angle: (-vx).atan2(-vy),
                age: frame.saturating_sub(reflec_frame),
                red,
                top: note.top,
            });
            slot.cadence += 1;
            if slot.cadence == 2 {
                slot.cadence = 0;
                // draws variant, x and y from the process-global
                // xorshift128 at. That stream is never reseeded
                //, so its absolute phase depends on how many cosmetic
                // draws menus and effects made before the match. Start from the
                // canonical words (a fresh-boot session) and keep the draw
                // order identical.
                let rng = self.random.get_or_insert_with(Rng::canonical);
                let variant = rng.below(3) as usize;
                slot.particles.push(ReflecParticle {
                    x: actor.x + rng.below(37) as i32 - 18,
                    y: actor.y + rng.below(37) as i32 - 18,
                    start: frame,
                    variant,
                    red,
                });
            }
        }
    }

    pub fn flights_into(&self, flights: &mut Vec<ReflecFlight>) {
        flights.clear();
        flights.extend(self.slots.iter().filter_map(|slot| slot.flight));
    }

    pub fn particles_into(&self, particles: &mut Vec<ReflecParticle>) {
        particles.clear();
        particles.extend(
            self.slots
                .iter()
                .flat_map(|slot| slot.particles.iter().copied()),
        );
    }
}
