use std::collections::{BinaryHeap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::Pcm;

const MAX_SFX_VOICES: usize = 64;
const MAX_CONVERTED_SFX: usize = 32;
type ConvertedSfx = (Arc<Pcm>, Arc<Vec<f32>>);

#[derive(Default)]
struct ConvertedSfxCache {
    entries: HashMap<usize, ConvertedSfx>,
    order: VecDeque<usize>,
}

impl ConvertedSfxCache {
    fn get(&mut self, key: usize, sfx: &Arc<Pcm>) -> Option<Arc<Vec<f32>>> {
        let (pcm, samples) = self.entries.get(&key)?;
        if !Arc::ptr_eq(pcm, sfx) {
            return None;
        }
        let samples = Arc::clone(samples);
        self.touch(key);
        Some(samples)
    }

    fn insert(&mut self, key: usize, sfx: Arc<Pcm>, samples: Arc<Vec<f32>>) {
        if !self.entries.contains_key(&key) && self.entries.len() >= MAX_CONVERTED_SFX {
            while let Some(oldest) = self.order.pop_front() {
                if self.entries.remove(&oldest).is_some() {
                    break;
                }
            }
        }
        self.entries.insert(key, (sfx, samples));
        self.touch(key);
    }

    fn touch(&mut self, key: usize) {
        if let Some(position) = self.order.iter().position(|&entry| entry == key) {
            self.order.remove(position);
        }
        self.order.push_back(key);
    }

    fn clear(&mut self) {
        self.entries.clear();
        self.order.clear();
    }
}

const POSITION_BITS: u32 = 32;
const POSITION_MASK: u64 = (1u64 << POSITION_BITS) - 1;
const GENERATION_MASK: u64 = (1u64 << (63 - POSITION_BITS)) - 1;
const PLAYING_BIT: u64 = 1u64 << 63;

fn pack_transport(playing: bool, generation: u64, position_frames: u64) -> u64 {
    let playing_bits = if playing { PLAYING_BIT } else { 0 };
    playing_bits
        | ((generation & GENERATION_MASK) << POSITION_BITS)
        | (position_frames & POSITION_MASK)
}

fn transport_playing(state: u64) -> bool {
    state & PLAYING_BIT != 0
}

fn transport_generation(state: u64) -> u64 {
    (state >> POSITION_BITS) & GENERATION_MASK
}

fn transport_position(state: u64) -> u64 {
    state & POSITION_MASK
}

pub(crate) struct RenderReport {
    pub generation: u64,
    pub playing: bool,
    pub start_frame: u64,
}

/// Fixed-format mixer shared by the UI thread and the cpal callback.
///
/// The callback snapshots the small transport state, clones the current song handle briefly, and
/// mixes from fixed-format buffers prepared by [`Mixer::set_song`] and [`Mixer::trigger`]. It
/// performs no heap allocation.
pub struct Mixer {
    pub(crate) rate: u32,
    pub(crate) channels: u16,
    /// Playing flag, generation and position packed into one atomic so the audio callback
    /// snapshots and commits a block without taking a mutex.
    transport: AtomicU64,
    song: Mutex<Option<Arc<Song>>>,
    sfx: Mutex<SfxQueue>,
    converted_sfx: Mutex<ConvertedSfxCache>,
}

struct Song {
    samples: SongSamples,
    frames: usize,
    channels: u16,
    lead_frames: u64,
}

enum SongSamples {
    Shared(Arc<Pcm>),
    Converted(Vec<f32>),
}

impl Song {
    fn new(pcm: Arc<Pcm>, rate: u32, channels: u16, lead_s: f64) -> Option<Self> {
        if pcm.rate == 0 || pcm.channels == 0 {
            return None;
        }

        let (samples, frames) = if pcm.rate == rate && pcm.channels == channels {
            let frames = pcm.samples.len() / usize::from(channels);
            (SongSamples::Shared(pcm), frames)
        } else {
            let converted = convert_pcm(&pcm, rate, channels);
            let frames = converted.len() / usize::from(channels);
            (SongSamples::Converted(converted), frames)
        };

        Some(Self {
            samples,
            frames,
            channels,
            lead_frames: seconds_to_frames(lead_s, rate),
        })
    }

    fn sample(&self, frame: usize, channel: usize) -> f32 {
        let channels = usize::from(self.channels);
        let index = frame * channels + channel;
        match &self.samples {
            SongSamples::Shared(pcm) => pcm.samples[index],
            SongSamples::Converted(samples) => samples[index],
        }
    }
}

struct SfxVoice {
    samples: Arc<Vec<f32>>,
    frames: usize,
    start_frame: u64,
    gain: f32,
    /// Keyed looping voices play until released (long-note keep sounds); one-shot voices
    /// have `loop_key` empty and end at their last frame.
    loop_key: String,
    release_after_loop: bool,
    release_frame: Option<u64>,
    release_end_frame: Option<u64>,
}

struct ScheduledVoice {
    voice: SfxVoice,
    sequence: u64,
}

impl PartialEq for ScheduledVoice {
    fn eq(&self, other: &Self) -> bool {
        self.sequence == other.sequence && self.voice.start_frame == other.voice.start_frame
    }
}

impl Eq for ScheduledVoice {}

impl PartialOrd for ScheduledVoice {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ScheduledVoice {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other
            .voice
            .start_frame
            .cmp(&self.voice.start_frame)
            .then_with(|| other.sequence.cmp(&self.sequence))
    }
}

struct SfxQueue {
    active: Vec<SfxVoice>,
    pending: BinaryHeap<ScheduledVoice>,
    next_sequence: u64,
}

impl SfxQueue {
    fn new() -> Self {
        Self {
            active: Vec::with_capacity(MAX_SFX_VOICES),
            pending: BinaryHeap::new(),
            next_sequence: 0,
        }
    }

    fn enqueue(&mut self, voice: SfxVoice) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.wrapping_add(1);
        self.pending.push(ScheduledVoice { voice, sequence });
    }

    fn activate(&mut self, voice: SfxVoice) {
        if self.active.len() >= MAX_SFX_VOICES {
            let Some(oldest) = self
                .active
                .iter()
                .position(|active| active.loop_key.is_empty())
            else {
                return;
            };
            self.active.remove(oldest);
        }
        self.active.push(voice);
    }
}

impl Mixer {
    /// Create a mixer with a fixed output format.
    ///
    /// # Panics
    ///
    /// Panics if `rate` or `channels` is zero. These are invalid cpal configurations; callers
    /// should reject them before constructing a mixer.
    pub fn new(rate: u32, channels: u16) -> Self {
        assert!(rate > 0, "mixer output rate must be non-zero");
        assert!(channels > 0, "mixer output channels must be non-zero");
        Self {
            rate,
            channels,
            transport: AtomicU64::new(0),
            song: Mutex::new(None),
            sfx: Mutex::new(SfxQueue::new()),
            converted_sfx: Mutex::new(ConvertedSfxCache::default()),
        }
    }

    fn reset_transport(&self) -> u64 {
        let mut current = self.transport.load(Ordering::Acquire);
        loop {
            let generation = transport_generation(current).wrapping_add(1) & GENERATION_MASK;
            let next = pack_transport(false, generation, 0);
            match self.transport.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return generation,
                Err(actual) => current = actual,
            }
        }
    }

    /// Install a song that starts after `lead_s` seconds of silence.
    ///
    /// The song is converted to the mixer's rate and channel count now, not in the audio callback.
    /// Installing a song stops playback, resets the position to zero and drops pending effects.
    /// Negative, NaN or infinite lead values are treated as zero.
    pub fn set_song(&self, pcm: Arc<Pcm>, lead_s: f64) {
        let song = Song::new(pcm, self.rate, self.channels, lead_s).map(Arc::new);
        self.reset_transport();
        if let Ok(mut slot) = self.song.lock() {
            *slot = song;
        }
        self.clear_sfx();
    }

    /// Drop the current song, reset the position and clear pending effects.
    pub fn clear_song(&self) {
        self.reset_transport();
        if let Ok(mut slot) = self.song.lock() {
            *slot = None;
        }
        self.clear_sfx();
    }

    pub fn play(&self) -> u64 {
        let mut current = self.transport.load(Ordering::Acquire);
        loop {
            let generation = transport_generation(current).wrapping_add(1) & GENERATION_MASK;
            let next = pack_transport(true, generation, transport_position(current));
            match self.transport.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return generation,
                Err(actual) => current = actual,
            }
        }
    }

    pub fn pause(&self) {
        self.transport.fetch_and(!PLAYING_BIT, Ordering::AcqRel);
    }

    /// Stop playback and return to the start of the lead-in.
    pub fn stop(&self) {
        self.reset_transport();
        self.clear_sfx();
    }

    /// Queue a one-shot effect. It is mixed with the song until its samples run out.
    pub fn trigger(&self, sfx: Arc<Pcm>) {
        self.trigger_gain(sfx, 1.0);
    }

    /// Drop converted SFX buffers, for example after replacing the hit-sound bank.
    pub fn clear_sfx_cache(&self) {
        if let Ok(mut cache) = self.converted_sfx.lock() {
            cache.clear();
        }
    }

    /// Convert an effect to the mixer format before it is first triggered.
    ///
    /// Call during song loading or sound-bank installation so the first hit does not pay for
    /// resampling on the render thread. Returns false for an empty or invalid PCM buffer.
    pub fn preload_sfx(&self, sfx: Arc<Pcm>) -> bool {
        self.prepare_sfx(sfx).is_some()
    }

    /// Queue a one-shot effect with a linear gain applied at mix time.
    ///
    /// Negative, NaN or infinite gains are treated as silence. The gain is applied per-sample
    /// in the callback; a gain of zero still consumes a voice slot for simplicity — the effect
    /// is inaudible either way.
    ///
    /// A full table steals the oldest one-shot for the new effect: the voice triggered now is
    /// the one the player is listening for, while the arcade hit samples ring for more than a
    /// second and pile up in dense patterns. Keyed loops are never stolen; when they fill the
    /// whole table the new effect is dropped.
    pub fn trigger_gain(&self, sfx: Arc<Pcm>, gain: f32) {
        let start_frame = self.position_frames();
        self.schedule_gain_at(sfx, gain, start_frame);
    }

    /// Queue a one-shot at an output-stream frame. If that frame has passed, start at the next
    /// unrendered frame rather than dropping or partially playing the sample.
    pub fn schedule_gain_at(&self, sfx: Arc<Pcm>, gain: f32, start_frame: u64) {
        let Some(samples) = self.prepare_sfx(sfx) else {
            return;
        };
        let frames = samples.len() / usize::from(self.channels);
        if frames == 0 {
            return;
        }
        if let Ok(mut queue) = self.sfx.lock() {
            let start_frame = start_frame.max(self.position_frames());
            queue.enqueue(SfxVoice {
                samples,
                frames,
                start_frame,
                gain: if gain.is_finite() { gain.max(0.0) } else { 0.0 },
                loop_key: String::new(),
                release_after_loop: false,
                release_frame: None,
                release_end_frame: None,
            });
        }
    }

    fn prepare_sfx(&self, sfx: Arc<Pcm>) -> Option<Arc<Vec<f32>>> {
        if sfx.rate == 0 || sfx.channels == 0 {
            return None;
        }
        let key = Arc::as_ptr(&sfx) as usize;
        if let Ok(mut cache) = self.converted_sfx.lock() {
            if let Some(samples) = cache.get(key, &sfx) {
                return Some(samples);
            }
            let samples = Arc::new(convert_pcm(&sfx, self.rate, self.channels));
            if samples.is_empty() {
                return None;
            }
            cache.insert(key, sfx, Arc::clone(&samples));
            Some(samples)
        } else {
            let samples = convert_pcm(&sfx, self.rate, self.channels);
            (!samples.is_empty()).then(|| Arc::new(samples))
        }
    }

    /// Start a keyed looping effect. Re-keying an active loop is a no-op, so callers may
    /// re-assert the loop every frame without stacking voices. No-op when the slot cap is hit.
    pub fn trigger_loop(&self, key: &str, sfx: Arc<Pcm>, gain: f32) {
        let start_frame = self.position_frames();
        self.schedule_loop_at(key, sfx, gain, start_frame);
    }

    /// Queue a keyed loop at an output-stream frame.
    pub fn schedule_loop_at(&self, key: &str, sfx: Arc<Pcm>, gain: f32, start_frame: u64) {
        let Some(samples) = self.prepare_sfx(sfx) else {
            return;
        };
        let frames = samples.len() / usize::from(self.channels);
        if frames == 0 {
            return;
        }
        if let Ok(mut queue) = self.sfx.lock() {
            let start_frame = start_frame.max(self.position_frames());
            if queue
                .active
                .iter()
                .any(|voice| voice.loop_key == key && !voice.release_after_loop)
                || queue
                    .pending
                    .iter()
                    .any(|scheduled| scheduled.voice.loop_key == key)
            {
                return;
            }
            queue.enqueue(SfxVoice {
                samples,
                frames,
                start_frame,
                gain: if gain.is_finite() { gain.max(0.0) } else { 0.0 },
                loop_key: key.to_string(),
                release_after_loop: false,
                release_frame: None,
                release_end_frame: None,
            });
        }
    }

    /// Mark a loop for release: it keeps playing to the end of the current iteration and then
    /// retires, which avoids a hard mid-sample click. Unknown keys are ignored.
    pub fn release_loop(&self, key: &str) {
        self.release_loop_at(key, self.position_frames());
    }

    /// Release a keyed loop at an output-stream frame, preserving its current iteration.
    pub fn release_loop_at(&self, key: &str, frame: u64) {
        if let Ok(mut queue) = self.sfx.lock() {
            let position = self.position_frames();
            for voice in queue.active.iter_mut() {
                if voice.loop_key == key {
                    voice.release_frame = Some(frame);
                    if frame <= position {
                        voice.release_after_loop = true;
                    }
                }
            }
            let pending = std::mem::take(&mut queue.pending);
            let mut entries = pending.into_vec();
            for scheduled in &mut entries {
                let voice = &mut scheduled.voice;
                if voice.loop_key == key {
                    voice.release_frame = Some(frame);
                    if frame <= position {
                        voice.release_after_loop = true;
                    }
                }
            }
            queue.pending = BinaryHeap::from(entries);
        }
    }

    /// Drop every keyed loop at once (session end/restart). One-shots keep ringing.
    pub fn release_all_loops(&self) {
        if let Ok(mut queue) = self.sfx.lock() {
            queue.active.retain(|voice| voice.loop_key.is_empty());
            queue
                .pending
                .retain(|scheduled| scheduled.voice.loop_key.is_empty());
        }
    }

    /// Number of output frames consumed since the last reset.
    ///
    /// This includes the lead-in silence. Pausing stops advancement; stopping resets to zero.
    pub fn position_frames(&self) -> u64 {
        transport_position(self.transport.load(Ordering::Acquire))
    }
    /// Output sample rate this mixer renders at.
    pub fn rate(&self) -> u32 {
        self.rate
    }
    /// Output channel count this mixer renders at.
    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn is_playing(&self) -> bool {
        transport_playing(self.transport.load(Ordering::Acquire))
    }

    /// Fill `out` with interleaved output samples.
    ///
    /// Called by the cpal callback. Paused or stopped mixers write silence. The final trailing
    /// samples (when `out.len` is not a multiple of the channel count) are zeroed.
    pub(crate) fn render(&self, out: &mut [f32]) -> RenderReport {
        let channels = usize::from(self.channels);
        let frames = out.len() / channels;
        let transport = self.transport.load(Ordering::Acquire);
        let playing = transport_playing(transport);
        let generation = transport_generation(transport);
        let start_frame = transport_position(transport);
        if frames == 0 {
            out.fill(0.0);
            return RenderReport {
                generation,
                playing,
                start_frame,
            };
        }
        if !playing {
            out.fill(0.0);
            return RenderReport {
                generation,
                playing,
                start_frame,
            };
        }

        let song = self
            .song
            .lock()
            .ok()
            .and_then(|slot| slot.as_ref().cloned());
        let end_frame = start_frame.saturating_add(frames as u64);
        for frame in 0..frames {
            let position = start_frame.saturating_add(frame as u64);
            let output_start = frame * channels;
            for channel in 0..channels {
                out[output_start + channel] = song.as_ref().map_or(0.0, |song| {
                    if position < song.lead_frames {
                        return 0.0;
                    }
                    let song_frame = position - song.lead_frames;
                    if song_frame < song.frames as u64 {
                        song.sample(song_frame as usize, channel)
                    } else {
                        0.0
                    }
                });
            }
        }

        // Keep the queue critical section limited to effect mixing. Song rendering and the
        // per-sample soft clip do not touch it, so a producer waiting on the lock cannot delay
        // the callback's song output.
        {
            let mut queue = match self.sfx.lock() {
                Ok(queue) => queue,
                Err(poisoned) => poisoned.into_inner(),
            };

            let mut segment_start = start_frame;
            while segment_start < end_frame {
                while queue
                    .pending
                    .peek()
                    .is_some_and(|scheduled| scheduled.voice.start_frame <= segment_start)
                {
                    let Some(scheduled) = queue.pending.pop() else {
                        break;
                    };
                    let voice = scheduled.voice;
                    if voice.loop_key.is_empty()
                        && segment_start.saturating_sub(voice.start_frame) >= voice.frames as u64
                    {
                        continue;
                    }
                    queue.activate(voice);
                }

                let segment_end = queue.pending.peek().map_or(end_frame, |scheduled| {
                    scheduled.voice.start_frame.min(end_frame)
                });
                for voice in &mut queue.active {
                    if voice.frames == 0 {
                        continue;
                    }
                    let voice_start = segment_start.max(voice.start_frame);
                    if let Some(release) = voice.release_frame {
                        let release_position = segment_start.max(voice.start_frame).max(release);
                        if release_position < segment_end {
                            voice.release_after_loop = true;
                            if voice.release_end_frame.is_none() {
                                let relative = release_position.saturating_sub(voice.start_frame);
                                voice.release_end_frame = Some(
                                    voice.start_frame
                                        + (relative / voice.frames as u64 + 1)
                                            * voice.frames as u64,
                                );
                            }
                        }
                    }
                    let mut voice_end = segment_end;
                    if voice.loop_key.is_empty() {
                        voice_end = voice_end.min(voice.start_frame + voice.frames as u64);
                    } else if voice.release_after_loop {
                        if let Some(release_end) = voice.release_end_frame {
                            voice_end = voice_end.min(release_end);
                        }
                    }
                    for position in voice_start..voice_end {
                        let relative = (position - voice.start_frame) as usize;
                        let sample_frame = if voice.loop_key.is_empty() {
                            relative
                        } else {
                            relative % voice.frames
                        };
                        let output_start = ((position - start_frame) as usize) * channels;
                        let sample_start = sample_frame * channels;
                        for channel in 0..channels {
                            out[output_start + channel] +=
                                voice.samples[sample_start + channel] * voice.gain;
                        }
                    }
                }
                segment_start = segment_end;
            }

            let end_position = end_frame;
            queue.active.retain(|voice| {
                if voice.loop_key.is_empty() {
                    end_position < voice.start_frame.saturating_add(voice.frames as u64)
                } else {
                    !voice.release_after_loop
                        || voice.release_end_frame.is_none_or(|end| end_position < end)
                }
            });
        }
        for sample in out[..frames * channels].iter_mut() {
            *sample = soft_clip(*sample);
        }
        out[frames * channels..].fill(0.0);
        self.commit_render(transport, start_frame.saturating_add(frames as u64));
        RenderReport {
            generation,
            playing,
            start_frame,
        }
    }

    fn commit_render(&self, expected: u64, end_position: u64) {
        let generation = transport_generation(expected);
        let mut current = self.transport.load(Ordering::Acquire);
        loop {
            if transport_generation(current) != generation {
                return;
            }
            // A concurrent pause preserves the position rendered by this block (the device
            // has already queued it) while keeping the transport paused.
            let next = pack_transport(
                transport_playing(current),
                generation,
                end_position.min(POSITION_MASK),
            );
            match self.transport.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return,
                Err(actual) => current = actual,
            }
        }
    }

    fn clear_sfx(&self) {
        if let Ok(mut queue) = self.sfx.lock() {
            queue.active.clear();
            queue.pending.clear();
        }
    }
}

fn seconds_to_frames(seconds: f64, rate: u32) -> u64 {
    if !seconds.is_finite() || seconds <= 0.0 {
        0
    } else {
        (seconds * f64::from(rate)).round() as u64
    }
}

fn soft_clip(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.tanh()
    } else {
        0.0
    }
}

/// Convert `pcm` to the mixer format with linear interpolation and deterministic channel folding.
///
/// Channel rules (local, not arcade-verified):
/// - mono output averages all input channels;
/// - mono input is duplicated to every output channel;
/// - wider/the same output copies source channels modulo the source count;
/// - narrower multi-channel output averages source channels that share an output index.
fn convert_pcm(pcm: &Pcm, out_rate: u32, out_channels: u16) -> Vec<f32> {
    let in_channels = usize::from(pcm.channels);
    let in_frames = pcm.samples.len() / in_channels;
    if in_frames == 0 {
        return Vec::new();
    }

    let out_channels = usize::from(out_channels);
    let out_frames = if pcm.rate == out_rate {
        in_frames
    } else {
        ((in_frames as f64) * f64::from(out_rate) / f64::from(pcm.rate)).round() as usize
    };
    if pcm.rate == out_rate && in_channels == out_channels {
        return pcm.samples[..in_frames * in_channels].to_vec();
    }
    let mut out = Vec::with_capacity(out_frames.saturating_mul(out_channels));

    for frame in 0..out_frames {
        let source_position = if pcm.rate == out_rate {
            frame as f64
        } else {
            frame as f64 * f64::from(pcm.rate) / f64::from(out_rate)
        };
        let source0 = (source_position.floor() as usize).min(in_frames - 1);
        let source1 = (source0 + 1).min(in_frames - 1);
        let fraction = (source_position - source0 as f64) as f32;

        for channel in 0..out_channels {
            let first = channel_sample(pcm, in_channels, source0, channel, out_channels);
            let second = channel_sample(pcm, in_channels, source1, channel, out_channels);
            out.push(first + (second - first) * fraction);
        }
    }

    out
}

fn channel_sample(
    pcm: &Pcm,
    in_channels: usize,
    frame: usize,
    out_channel: usize,
    out_channels: usize,
) -> f32 {
    if out_channels == 1 && in_channels > 1 {
        let base = frame * in_channels;
        let sum: f32 = pcm.samples[base..base + in_channels].iter().sum();
        return sum / in_channels as f32;
    }
    if in_channels == 1 {
        return pcm.samples[frame];
    }
    if out_channels >= in_channels {
        return pcm.samples[frame * in_channels + out_channel % in_channels];
    }

    let base = frame * in_channels;
    let mut sum = 0.0;
    let mut count = 0;
    let mut source = out_channel;
    while source < in_channels {
        sum += pcm.samples[base + source];
        count += 1;
        source += out_channels;
    }
    sum / count as f32
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;
    use std::sync::Arc;

    use super::{convert_pcm, Mixer, SfxQueue, SfxVoice, MAX_CONVERTED_SFX};
    use crate::Pcm;

    fn pcm(rate: u32, channels: u16, samples: Vec<f32>) -> Arc<Pcm> {
        Arc::new(Pcm {
            rate,
            channels,
            samples,
        })
    }

    #[test]
    fn silence_and_pause_write_zero() {
        let mixer = Mixer::new(48_000, 2);
        let mut out = [1.0f32; 8];
        mixer.render(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0));

        mixer.play();
        mixer.render(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0));
        assert_eq!(mixer.position_frames(), 4);

        mixer.pause();
        let position = mixer.position_frames();
        mixer.render(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0));
        assert_eq!(mixer.position_frames(), position);
    }

    #[test]
    fn pause_preserves_loops_and_scheduled_events_for_resume() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 128]), 0.0);
        mixer.play();
        mixer.schedule_loop_at("active", pcm(1000, 1, vec![0.25; 4]), 1.0, 2);
        mixer.schedule_loop_at("future", pcm(1000, 1, vec![0.125; 8]), 1.0, 10);
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.5]), 1.0, 20);

        let mut first = vec![0.0f32; 4];
        mixer.render(&mut first);
        assert!(first[..2].iter().all(|sample| *sample == 0.0));
        assert!(first[2..]
            .iter()
            .all(|sample| (*sample - 0.25f32.tanh()).abs() < 1.0e-6));

        mixer.pause();
        let mut paused = vec![1.0f32; 8];
        mixer.render(&mut paused);
        assert!(paused.iter().all(|sample| *sample == 0.0));
        assert_eq!(mixer.position_frames(), 4);

        mixer.play();
        let mut resumed = vec![0.0f32; 20];
        mixer.render(&mut resumed);
        assert!(resumed[..6]
            .iter()
            .all(|sample| (*sample - 0.25f32.tanh()).abs() < 1.0e-6));
        assert!(resumed[6..16]
            .iter()
            .all(|sample| (*sample - 0.375f32.tanh()).abs() < 1.0e-6));
        assert!((resumed[16] - 0.875f32.tanh()).abs() < 1.0e-6);
        assert!(resumed[17..]
            .iter()
            .all(|sample| (*sample - 0.375f32.tanh()).abs() < 1.0e-6));
        assert_eq!(mixer.position_frames(), 24);
    }

    #[test]
    fn song_starts_after_lead_and_position_advances() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![1.0; 10]), 0.1);
        mixer.play();

        let mut lead = vec![0.0f32; 100];
        mixer.render(&mut lead);
        assert_eq!(mixer.position_frames(), 100);
        assert!(lead.iter().all(|sample| *sample == 0.0));

        let mut body = vec![0.0f32; 20];
        mixer.render(&mut body);
        assert_eq!(mixer.position_frames(), 120);
        assert!(body[..10].iter().all(|sample| *sample > 0.5));
        assert!(body[10..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn resamples_44100_to_48000_with_correct_length() {
        let mixer = Mixer::new(48_000, 1);
        mixer.set_song(pcm(44_100, 1, vec![1.0; 44_100]), 0.0);
        mixer.play();

        let mut out = vec![0.0f32; 48_000];
        mixer.render(&mut out);
        assert!(out.iter().all(|sample| *sample > 0.5));
        assert_eq!(mixer.position_frames(), 48_000);

        let mut tail = [0.0f32; 1];
        mixer.render(&mut tail);
        assert!(tail[0].abs() < 1.0e-6);
    }

    #[test]
    fn sfx_mixes_and_soft_clip_stays_in_range() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![1.0; 5]), 0.0);
        mixer.play();
        mixer.trigger(pcm(1000, 1, vec![1.0; 5]));

        let mut out = vec![0.0f32; 10];
        mixer.render(&mut out);
        assert!(out.iter().all(|sample| sample.abs() <= 1.0));
        assert!(out[..5].iter().all(|sample| *sample > 0.9));
        assert!(out[5..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn scheduled_one_shot_starts_on_its_output_frame() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 32]), 0.0);
        mixer.play();
        mixer.schedule_gain_at(pcm(1000, 1, vec![1.0; 3]), 1.0, 5);

        let mut out = vec![0.0f32; 10];
        mixer.render(&mut out);
        assert!(out[..5].iter().all(|sample| *sample == 0.0));
        assert!(out[5..8].iter().all(|sample| *sample > 0.5));
        assert!(out[8..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn pending_voices_pop_in_start_then_insertion_order() {
        let mut queue = SfxQueue::new();
        for (start_frame, key) in [(5, "first"), (4, "early"), (5, "second"), (5, "third")] {
            queue.enqueue(SfxVoice {
                samples: Arc::new(vec![0.0]),
                frames: 1,
                start_frame,
                gain: 1.0,
                loop_key: key.to_owned(),
                release_after_loop: false,
                release_frame: None,
                release_end_frame: None,
            });
        }
        let mut order = Vec::new();
        while let Some(scheduled) = queue.pending.pop() {
            order.push(scheduled.voice.loop_key);
        }
        assert_eq!(order, ["early", "first", "second", "third"]);
    }

    #[test]
    fn one_shot_due_on_the_last_callback_frame_is_not_dropped() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 16]), 0.0);
        mixer.play();
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.25]), 1.0, 9);

        let mut out = [0.0f32; 10];
        mixer.render(&mut out);
        assert!(out[..9].iter().all(|sample| *sample == 0.0));
        assert!((out[9] - 0.25f32.tanh()).abs() < 1.0e-6);
    }

    #[test]
    #[ignore = "release-mode mixer microbenchmark"]
    fn dense_loop_callback_benchmark() {
        let mixer = Mixer::new(48_000, 2);
        mixer.set_song(pcm(48_000, 2, vec![0.0; 48_000 * 2]), 0.0);
        mixer.play();
        let loop_pcm = pcm(48_000, 2, vec![0.01; 256 * 2]);
        for index in 0..32 {
            mixer.schedule_loop_at(&format!("keep{index}"), Arc::clone(&loop_pcm), 0.5, 0);
        }
        let mut out = [0.0f32; 480];
        let started = std::time::Instant::now();
        for _ in 0..5000 {
            mixer.render(&mut out);
        }
        let elapsed = started.elapsed();
        println!(
            "5000 callbacks, 32 active loops: {:.2} us/callback",
            elapsed.as_secs_f64() * 1_000_000.0 / 5000.0
        );
        assert!(out.iter().all(|sample| sample.is_finite()));
    }

    #[test]
    fn late_scheduled_one_shot_starts_at_the_next_unrendered_frame() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 32]), 0.0);
        mixer.play();

        let mut elapsed = [0.0f32; 10];
        mixer.render(&mut elapsed);
        mixer.schedule_gain_at(pcm(1000, 1, vec![1.0; 3]), 1.0, 5);

        let mut out = [0.0f32; 5];
        mixer.render(&mut out);
        assert!(out[..3].iter().all(|sample| *sample > 0.5));
        assert!(out[3..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn scheduled_hits_are_not_limited_by_active_voice_capacity() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 256]), 0.0);
        mixer.play();
        for event in (0..100).rev() {
            mixer.schedule_gain_at(pcm(1000, 1, vec![0.25]), 1.0, event as u64 * 2);
        }

        let mut out = vec![0.0f32; 200];
        mixer.render(&mut out);
        let hits = out.iter().filter(|sample| **sample > 0.0).count();
        assert_eq!(hits, 100);
    }

    #[test]
    fn ascending_schedule_starts_each_one_shot_on_its_output_frame() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 2048]), 0.0);
        mixer.play();
        let hit = pcm(1000, 1, vec![0.25]);
        for event in 0..1024u64 {
            mixer.schedule_gain_at(Arc::clone(&hit), 1.0, event * 2);
        }

        let mut out = vec![0.0f32; 2048];
        mixer.render(&mut out);
        for event in 0..1024 {
            assert!((out[event * 2] - 0.25f32.tanh()).abs() < 1.0e-6);
            assert_eq!(out[event * 2 + 1], 0.0);
        }
    }

    #[test]
    fn released_future_loops_do_not_block_later_scheduled_hits() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 64]), 0.0);
        mixer.play();
        mixer.schedule_loop_at("first", pcm(1000, 1, vec![0.1]), 1.0, 10);
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.2]), 1.0, 20);
        mixer.schedule_loop_at("second", pcm(1000, 1, vec![0.1]), 1.0, 30);
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.4]), 1.0, 40);

        mixer.release_all_loops();
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.3]), 1.0, 45);

        let mut out = vec![0.0f32; 50];
        mixer.render(&mut out);
        assert!((out[20] - 0.2f32.tanh()).abs() < 1.0e-6);
        assert!((out[40] - 0.4f32.tanh()).abs() < 1.0e-6);
        assert!((out[45] - 0.3f32.tanh()).abs() < 1.0e-6);
        assert!(out[..10].iter().all(|sample| *sample == 0.0));
        assert!(out[10..20].iter().all(|sample| *sample == 0.0));
        assert!(out[30..40].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn scheduled_loop_releases_at_the_next_iteration_boundary() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 64]), 0.0);
        mixer.play();
        mixer.schedule_loop_at("keep", pcm(1000, 1, vec![1.0; 4]), 1.0, 3);
        mixer.release_loop_at("keep", 6);

        let mut out = vec![0.0f32; 12];
        mixer.render(&mut out);
        assert!(out[3..7].iter().all(|sample| *sample > 0.5));
        assert!(out[7..].iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn releasing_a_future_loop_preserves_other_scheduled_hits() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 64]), 0.0);
        mixer.play();
        mixer.schedule_loop_at("keep", pcm(1000, 1, vec![0.5]), 1.0, 10);
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.25]), 1.0, 20);
        mixer.schedule_gain_at(pcm(1000, 1, vec![0.75]), 1.0, 30);
        mixer.release_loop_at("keep", 12);

        let mut out = vec![0.0f32; 40];
        mixer.render(&mut out);
        assert!(out[10..13].iter().all(|sample| *sample > 0.0));
        assert!(out[13..20].iter().all(|sample| *sample == 0.0));
        assert!((out[20] - 0.25f32.tanh()).abs() < 1.0e-6);
        assert!((out[30] - 0.75f32.tanh()).abs() < 1.0e-6);
    }

    #[test]
    fn loop_voice_wraps_and_releases_after_current_iteration() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 500]), 0.0);
        mixer.play();
        // A 10-frame loop keyed "keep42": after 25 rendered frames it must have wrapped
        // (still audible past its own length).
        mixer.trigger_loop("keep42", pcm(1000, 1, vec![1.0; 10]), 1.0);

        let mut out = vec![0.0f32; 25];
        mixer.render(&mut out);
        assert!(
            out.iter().all(|sample| *sample > 0.0),
            "a wrapping loop is audible in every frame: {out:?}"
        );

        // Re-triggering the same key must not stack a second voice: with two voices the
        // mixed sample would double (gain 1.0 + 1.0 clipped at 1.0 either way, so assert on
        // the release behaviour instead — a released loop must fall silent after at most one
        // full iteration, while an active one never does).
        mixer.trigger_loop("keep42", pcm(1000, 1, vec![1.0; 10]), 1.0);
        mixer.release_loop("keep42");
        // The release takes effect at the loop boundary: after 11 more frames the voice must
        // be retired regardless of where inside the iteration the release landed.
        let mut tail = vec![1.0f32; 11];
        mixer.render(&mut tail);
        assert!(
            tail.contains(&0.0),
            "released loop must end at its iteration boundary: {tail:?}"
        );
        let mut after = vec![9.0f32; 4];
        mixer.render(&mut after);
        assert!(
            after.iter().all(|sample| *sample == 0.0),
            "the loop must stay retired: {after:?}"
        );
    }

    #[test]
    fn release_all_loops_drops_every_keyed_voice() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 500]), 0.0);
        mixer.play();
        mixer.trigger_loop("a", pcm(1000, 1, vec![1.0; 8]), 1.0);
        mixer.trigger_loop("b", pcm(1000, 1, vec![1.0; 8]), 1.0);
        mixer.release_all_loops();

        let mut out = vec![1.0f32; 12];
        mixer.render(&mut out);
        assert!(
            out.iter().all(|sample| *sample == 0.0),
            "release_all must silence every loop immediately: {out:?}"
        );
    }

    #[test]
    fn a_full_table_steals_the_oldest_one_shot_for_the_new_effect() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 4_000]), 0.0);
        mixer.play();
        // One keyed loop plus 63 one-shots fill the table. The oldest one-shot is the only
        // audible voice of the 63, so whether it survives is readable from the output.
        mixer.trigger_loop("keep1", pcm(1000, 1, vec![0.0; 10]), 1.0);
        mixer.trigger_gain(pcm(1000, 1, vec![1.0; 100]), 1.0);
        for _ in 1..63 {
            mixer.trigger_gain(pcm(1000, 1, vec![1.0; 100]), 0.0);
        }

        // The 65th effect is the hit the player just made: it must be heard, and it replaces
        // the oldest one-shot rather than being dropped (0.5 soft-clipped, not 1.0 + 0.5).
        mixer.trigger_gain(pcm(1000, 1, vec![0.5; 100]), 1.0);
        let mut out = vec![0.0f32; 100];
        mixer.render(&mut out);
        let expected = 0.5f32.tanh();
        assert!(
            out.iter().all(|sample| (sample - expected).abs() < 1.0e-4),
            "the new effect must replace the oldest one-shot: {out:?}"
        );
    }

    #[test]
    fn a_full_table_of_loops_still_drops_the_new_effect() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 4_000]), 0.0);
        mixer.play();
        for index in 0..64 {
            mixer.trigger_loop(&format!("keep{index}"), pcm(1000, 1, vec![0.0; 10]), 1.0);
        }
        mixer.trigger_gain(pcm(1000, 1, vec![0.5; 100]), 1.0);

        let mut out = vec![1.0f32; 100];
        mixer.render(&mut out);
        assert!(
            out.iter().all(|sample| *sample == 0.0),
            "keyed loops are never stolen, so the one-shot is dropped: {out:?}"
        );
    }

    #[test]
    fn converted_sfx_cache_is_bounded_and_reused() {
        let mixer = Mixer::new(1000, 1);
        let reused = pcm(500, 1, vec![0.25; 8]);
        for _ in 0..4 {
            mixer.trigger(Arc::clone(&reused));
        }
        assert_eq!(mixer.converted_sfx.lock().unwrap().entries.len(), 1);

        for index in 1..=(MAX_CONVERTED_SFX + 8) {
            mixer.trigger(pcm(500, 1, vec![index as f32 * 0.001; 4]));
        }
        assert_eq!(
            mixer.converted_sfx.lock().unwrap().entries.len(),
            MAX_CONVERTED_SFX
        );

        mixer.clear_sfx_cache();
        assert!(mixer.converted_sfx.lock().unwrap().entries.is_empty());
    }

    #[test]
    fn preload_converts_once_without_triggering_a_voice() {
        let mixer = Mixer::new(48_000, 1);
        let sfx = pcm(44_100, 1, vec![0.25; 441]);

        assert!(mixer.preload_sfx(Arc::clone(&sfx)));
        let first = mixer.prepare_sfx(Arc::clone(&sfx)).unwrap();
        let second = mixer.prepare_sfx(Arc::clone(&sfx)).unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(mixer.sfx.lock().unwrap().pending.len(), 0);

        mixer.set_song(pcm(48_000, 1, vec![0.0; 8]), 0.0);
        mixer.play();
        let mut out = [0.0f32; 8];
        mixer.render(&mut out);
        assert!(out.iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn same_format_conversion_copies_only_complete_frames() {
        let input = Pcm {
            rate: 48_000,
            channels: 2,
            samples: vec![0.1, 0.2, 0.3, 0.4, 0.5],
        };
        assert_eq!(convert_pcm(&input, 48_000, 2), vec![0.1, 0.2, 0.3, 0.4]);
    }

    #[test]
    fn stale_transport_generations_cannot_advance_the_position() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 64]), 0.0);
        let first = mixer.play();
        let stale_state = mixer.transport.load(Ordering::Acquire);

        let mut out = vec![0.0f32; 4];
        let report = mixer.render(&mut out);
        assert_eq!(report.generation, first);
        assert_eq!(report.start_frame, 0);
        assert_eq!(mixer.position_frames(), 4);

        mixer.pause();
        let resumed = mixer.play();
        assert_ne!(resumed, first);
        mixer.commit_render(stale_state, 100);
        assert_eq!(
            mixer.position_frames(),
            4,
            "a block from an older transport generation must not move the resumed song"
        );

        mixer.stop();
        assert!(!mixer.is_playing());
        assert_eq!(mixer.position_frames(), 0);
    }

    #[test]
    fn pause_during_render_keeps_the_rendered_position() {
        let mixer = Mixer::new(1000, 1);
        mixer.set_song(pcm(1000, 1, vec![0.0; 64]), 0.0);
        mixer.play();
        let in_flight = mixer.transport.load(Ordering::Acquire);

        mixer.pause();
        mixer.commit_render(in_flight, 4);
        assert!(!mixer.is_playing());
        assert_eq!(mixer.position_frames(), 4);
    }
}
