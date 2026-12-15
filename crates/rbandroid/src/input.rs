//! Decoding Android motion events into raw pointer samples.
//!
//! Every sample carries the event's hardware timestamp (`AMotionEvent_getEventTime`, nanoseconds
//! in the `CLOCK_MONOTONIC` / `System.nanoTime` time base — the same base as `AChoreographer`
//! frame callbacks and AAudio timestamps). Coordinates are surface pixels; the render thread maps
//! them to logical playfield pixels with the current surface size.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchAction {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawTouch {
    pub pointer: i32,
    pub action: TouchAction,
    pub x: f32,
    pub y: f32,
    pub event_time_ns: i64,
}

/// Owns a native event copy returned by `AMotionEvent_fromJava` and releases it exactly once.
#[must_use = "the owned native event is released when dropped"]
pub(crate) struct OwnedNativeEvent<T> {
    raw: *const T,
    // SAFETY: Called once at Drop only after `new` accepts a matching live pointer.
    release: unsafe extern "C" fn(*const T),
}

impl<T> OwnedNativeEvent<T> {
    /// Takes ownership of a non-null native event; a null pointer yields `None` and is not
    /// passed to `release`.
    ///
    /// # Safety
    ///
    /// `raw` must be null or a live pointer accepted by `release`, which must tolerate being
    /// called exactly once while the pointee is still valid.
    // SAFETY: The caller must uphold the pointer and release contract documented above.
    pub(crate) unsafe fn new(
        raw: *const T,
        // SAFETY: `release` must accept the non-null pointer for one call during `Drop`.
        release: unsafe extern "C" fn(*const T),
    ) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self { raw, release })
        }
    }

    pub(crate) fn as_ptr(&self) -> *const T {
        self.raw
    }
}

impl<T> Drop for OwnedNativeEvent<T> {
    fn drop(&mut self) {
        // SAFETY: `new` accepted only a live non-null pointer paired with its release function.
        unsafe { (self.release)(self.raw) };
    }
}

#[cfg(target_os = "android")]
pub(crate) mod ffi {
    use super::{RawTouch, TouchAction};
    use ndk_sys::{
        AInputEvent, AMotionEvent_getAction, AMotionEvent_getEventTime,
        AMotionEvent_getHistoricalEventTime, AMotionEvent_getHistoricalX,
        AMotionEvent_getHistoricalY, AMotionEvent_getHistorySize, AMotionEvent_getPointerCount,
        AMotionEvent_getPointerId, AMotionEvent_getX, AMotionEvent_getY,
        AMOTION_EVENT_ACTION_CANCEL, AMOTION_EVENT_ACTION_DOWN, AMOTION_EVENT_ACTION_MASK,
        AMOTION_EVENT_ACTION_MOVE, AMOTION_EVENT_ACTION_POINTER_DOWN,
        AMOTION_EVENT_ACTION_POINTER_INDEX_MASK, AMOTION_EVENT_ACTION_POINTER_INDEX_SHIFT,
        AMOTION_EVENT_ACTION_POINTER_UP, AMOTION_EVENT_ACTION_UP,
    };

    /// Samples produced by one `MotionEvent`. A `MOVE` reports every pointer;
    /// `POINTER_DOWN`/`UP` report only the pointer named by the action index; `CANCEL` releases
    /// every pointer.
    ///
    /// # Safety
    /// `event` must be a valid `AInputEvent` obtained from `AMotionEvent_fromJava` while the Java
    /// `MotionEvent` is still alive.
    // SAFETY: All event access below relies on the live native event guaranteed by the caller.
    pub unsafe fn decode_motion_event(event: *const AInputEvent) -> Vec<RawTouch> {
        let action = AMotionEvent_getAction(event) as u32;
        let masked = action & AMOTION_EVENT_ACTION_MASK;
        let index = ((action & AMOTION_EVENT_ACTION_POINTER_INDEX_MASK)
            >> AMOTION_EVENT_ACTION_POINTER_INDEX_SHIFT) as usize;
        let time = AMotionEvent_getEventTime(event);
        let count = AMotionEvent_getPointerCount(event);
        if count == 0 {
            return Vec::new();
        }
        let sample = |pointer: usize, action: TouchAction| RawTouch {
            pointer: AMotionEvent_getPointerId(event, pointer),
            action,
            x: AMotionEvent_getX(event, pointer),
            y: AMotionEvent_getY(event, pointer),
            event_time_ns: time,
        };
        let all = |action: TouchAction| (0..count).map(|pointer| sample(pointer, action)).collect();
        match masked {
            AMOTION_EVENT_ACTION_DOWN => vec![sample(0, TouchAction::Down)],
            AMOTION_EVENT_ACTION_UP => vec![sample(0, TouchAction::Up)],
            AMOTION_EVENT_ACTION_MOVE => {
                let history = AMotionEvent_getHistorySize(event);
                let mut samples = Vec::with_capacity((history + 1) * count);
                for history_index in 0..history {
                    let historical_time = AMotionEvent_getHistoricalEventTime(event, history_index);
                    for pointer in 0..count {
                        samples.push(RawTouch {
                            pointer: AMotionEvent_getPointerId(event, pointer),
                            action: TouchAction::Move,
                            x: AMotionEvent_getHistoricalX(event, pointer, history_index),
                            y: AMotionEvent_getHistoricalY(event, pointer, history_index),
                            event_time_ns: historical_time,
                        });
                    }
                }
                samples.extend(all(TouchAction::Move));
                samples
            }
            AMOTION_EVENT_ACTION_POINTER_DOWN => {
                vec![sample(
                    index.min(count.saturating_sub(1)),
                    TouchAction::Down,
                )]
            }
            AMOTION_EVENT_ACTION_POINTER_UP => {
                vec![sample(index.min(count.saturating_sub(1)), TouchAction::Up)]
            }
            AMOTION_EVENT_ACTION_CANCEL => all(TouchAction::Up),
            other => {
                log::debug!("ignoring motion action {other}");
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::OwnedNativeEvent;

    static RELEASES: AtomicUsize = AtomicUsize::new(0);
    static LAST_RELEASED: AtomicUsize = AtomicUsize::new(0);

    // SAFETY: The test callback records the pointer value without dereferencing it.
    unsafe extern "C" fn release(ptr: *const u8) {
        LAST_RELEASED.store(ptr as usize, Ordering::SeqCst);
        RELEASES.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn owned_native_event_releases_once_on_normal_and_unwind_paths() {
        RELEASES.store(0, Ordering::SeqCst);
        LAST_RELEASED.store(0, Ordering::SeqCst);
        let pointer = 0x1234usize as *const u8;

        // SAFETY: `release` only records the pointer and accepts any non-null pointer.
        let event = unsafe { OwnedNativeEvent::new(pointer, release) }.expect("non-null event");
        assert_eq!(event.as_ptr(), pointer);
        drop(event);
        assert_eq!(RELEASES.load(Ordering::SeqCst), 1);
        assert_eq!(LAST_RELEASED.load(Ordering::SeqCst), pointer as usize);

        // SAFETY: Null is explicitly accepted without calling `release`.
        let null = unsafe { OwnedNativeEvent::new(std::ptr::null::<u8>(), release) };
        assert!(null.is_none());
        assert_eq!(
            RELEASES.load(Ordering::SeqCst),
            1,
            "a null event must not be released"
        );

        let panicked = catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: `release` only records the pointer and accepts any non-null pointer.
            let _event = unsafe { OwnedNativeEvent::new(pointer, release) }.unwrap();
            panic!("decode failed");
        }));
        assert!(panicked.is_err());
        assert_eq!(
            RELEASES.load(Ordering::SeqCst),
            2,
            "unwinding must release a live event exactly once"
        );
    }
}
