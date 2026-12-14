// Browser audio lifecycle for the viewer.
//
// The page owns playback intent and status messages. This module owns WebAudio objects, decoded
// buffers, source replacement, clock offsets, and hit-sound playback. It has no DOM dependency.

import { EVENT_KIND, PACKED_EVENTS_HEADER, PACKED_EVENT_STRIDE } from './viewer.mjs';

export class AudioEngine {
  constructor(resources, contextFactory = defaultContextFactory) {
    this.resources = resources;
    this.contextFactory = contextFactory;
    this.context = null;
    this.masterGain = null;
    this.sfxGains = [];
    this.buffer = null;
    this.source = null;
    this.kind = null;
    this.src = null;
    this.ok = false;
    this.token = 0;
    this.startOffset = 0;
    this.startContext = 0;
    this.offset = 0;
    this.volume = 0.8;
    this.sfxBuffers = new Map();
    this.sfxToken = 0;
    this.sfxLoading = null;
    this.sfxSet = 'default1';
    this.sfxPlayed = 0;
    this.seenSfx = new Set();
  }

  ensureContext() {
    if (!this.context) {
      const Context = this.contextFactory();
      if (!Context) return null;
      // Interactive latency hint: hit sounds must land as close to the tap as the
      // browser allows; fall back to the default context where the hint is rejected.
      try {
        this.context = new Context({ latencyHint: 'interactive' });
      } catch {
        this.context = new Context();
      }
      this.masterGain = this.context.createGain();
      this.masterGain.gain.value = this.volume;
      this.masterGain.connect(this.context.destination);
    }
    if (this.context.state === 'suspended') this.context.resume().catch(() => {});
    return this.context;
  }

  setVolume(volume) {
    this.volume = volume;
    if (this.masterGain) this.masterGain.gain.value = volume;
  }

  hasBuffer() {
    return this.buffer !== null;
  }

  isPlaying() {
    return this.source !== null;
  }

  isPending() {
    return this.isPlaying() && this.context.currentTime < this.startContext;
  }

  kindName() {
    return this.kind;
  }

  sfxSetName() {
    return this.sfxSet;
  }

  setSfxSetName(set) {
    this.sfxSet = String(set);
  }

  sfxCount() {
    return this.sfxBuffers.size;
  }

  sfxPlayedCount() {
    return this.sfxPlayed;
  }

  setOffset(offset) {
    this.offset = Number.isFinite(offset) ? offset : 0;
  }

  clockTime(fallback, speed) {
    if (!this.context) return fallback;
    return this.startOffset + (this.context.currentTime - this.startContext) * speed + this.offset;
  }

  async loadFile(file, options) {
    const token = ++this.token;
    try {
      const data = await file.arrayBuffer();
      await this.decode(data, 'file', file.name, null, token, options);
    } catch (error) {
      if (token === this.token) {
        this.ok = false;
        options.onReadError?.(error);
      }
    }
  }

  async loadSong(song, options) {
    const token = ++this.token;
    try {
      const resource = await this.resources.audioData(song);
      if (resource) {
        await this.decode(resource.data, 'song', song.title, resource.url, token, options);
      }
    } catch (error) {
      if (token === this.token) {
        this.ok = false;
        options.onReadError?.(error);
      }
    }
  }

  async decode(data, kind, label, src, token, options) {
    const context = this.ensureContext();
    if (!context) return;
    try {
      const buffer = await context.decodeAudioData(data);
      if (token !== this.token) return;
      this.stopSource();
      this.buffer = buffer;
      this.kind = kind;
      this.src = src;
      this.ok = true;
      const playback = options.getPlayback?.() ?? options;
      this.seek(playback.time, playback.playing, playback.speed);
    } catch (error) {
      if (token === this.token) {
        this.ok = false;
        options.onDecodeError?.(label, error);
      }
    }
  }

  seek(time, playing, speed) {
    if (!this.buffer) return;
    if (playing) {
      this.startAt(time, speed);
    } else {
      this.stopSource();
      this.startOffset = Math.max(0, Math.min(time - this.offset, this.buffer.duration));
      this.startContext = this.context ? this.context.currentTime : 0;
    }
  }

  startAt(time, speed) {
    const context = this.ensureContext();
    if (!context || !this.buffer) return;
    this.stopSource();
    const position = time - this.offset;
    if (position >= this.buffer.duration) return;
    const offset = Math.max(0, position);
    const source = context.createBufferSource();
    source.buffer = this.buffer;
    source.playbackRate.value = speed;
    source.connect(this.masterGain || context.destination);
    source.onended = () => {
      if (this.source === source) this.source = null;
    };
    const now = context.currentTime;
    const start = now + Math.max(0, -position) / speed;
    source.start(start, offset);
    this.source = source;
    this.startOffset = offset;
    this.startContext = start;
  }

  stopSource() {
    const source = this.source;
    this.source = null;
    if (!source) return;
    try {
      source.onended = null;
      source.stop();
    } catch {
      // The source may have ended between clearing the reference and stopping it.
    }
    source.disconnect();
  }

  clear() {
    this.token += 1;
    this.stopSource();
    this.buffer = null;
    this.src = null;
    this.kind = null;
    this.ok = false;
  }

  async loadSfxSet(set, manifest) {
    this.sfxSet = String(set);
    const token = ++this.sfxToken;
    const context = this.ensureContext();
    if (!manifest || !context) {
      this.sfxBuffers = new Map();
      return;
    }
    const entries = await Promise.all(
      Object.entries(manifest).map(async ([key, file]) => {
        try {
          const data = await this.resources.sfxData(file);
          const buffer = await context.decodeAudioData(data);
          return [key, buffer];
        } catch {
          return null;
        }
      }),
    );
    if (this.sfxToken !== token) return;
    this.sfxBuffers = new Map(entries.filter(Boolean));
    this.sfxSet = set;
  }

  clearSfx() {
    this.sfxToken += 1;
    this.sfxBuffers = new Map();
  }

  ensureSfxLoaded(enabled, set, manifest) {
    if (!enabled || this.sfxBuffers.size > 0 || this.sfxLoading) return;
    this.sfxLoading = this.loadSfxSet(set, manifest).finally(() => {
      this.sfxLoading = null;
    });
  }

  playEvent(row, enabled) {
    if (!enabled || !this.context || this.sfxBuffers.size === 0) return;
    if (row[7] === 0) return;
    const [, player, , kind, grade] = row;
    const kindCode = legacyKindCode(kind);
    const key = sfxKey(kindCode, grade);
    if (key == null) return;
    this.startSfx(player, kindCode === EVENT_KIND.hit, key);
  }

  /// Play a packed judgement snapshot (`[total, count, rows...]`) with one source per exact
  /// `(frame, player, key)` group. Sources start immediately; the return value is the log total.
  playEvents(packed, enabled) {
    const total = packed.length >= PACKED_EVENTS_HEADER ? packed[0] : 0;
    if (!enabled || !this.context || this.sfxBuffers.size === 0) return total;
    const count = packed[1];
    if (
      !Number.isInteger(count) ||
      count < 0 ||
      packed.length < PACKED_EVENTS_HEADER + count * PACKED_EVENT_STRIDE
    ) {
      return total;
    }
    const seen = this.seenSfx;
    seen.clear();
    for (let index = 0; index < count; index += 1) {
      const offset = PACKED_EVENTS_HEADER + index * PACKED_EVENT_STRIDE;
      const frame = packed[offset];
      const player = packed[offset + 1];
      if (packed[offset + 7] === 0) continue;
      const kind = packed[offset + 3];
      const key = sfxKey(kind, packed[offset + 4]);
      if (key == null) continue;
      // frame and player are integers; 1024 leaves room for all u8 players and four sound keys.
      const group = frame * 1024 + player * 4 + key;
      if (seen.has(group)) continue;
      seen.add(group);
      this.startSfx(player, kind === EVENT_KIND.hit, key);
    }
    return total;
  }

  startSfx(player, isHit, key) {
    let buffer = this.sfxBuffers.get(SFX_KEYS[key]) || null;
    if (!buffer && key === SFX_KEY_LONG_END) buffer = this.sfxBuffers.get('just') || null;
    if (!buffer) return;
    if (player === 1 && isHit) buffer = this.sfxBuffers.get('rival') || buffer;
    const source = this.context.createBufferSource();
    source.buffer = buffer;
    const side = player === 0 ? 0 : 1;
    if (!this.sfxGains[side]) {
      const gain = this.context.createGain();
      gain.gain.value = side === 0 ? 0.75 : 0.45;
      gain.connect(this.masterGain);
      this.sfxGains[side] = gain;
    }
    source.connect(this.sfxGains[side]);
    source.start();
    this.sfxPlayed += 1;
  }

  snapshot(useSongAudio, useSfx) {
    return {
      kind: this.kind,
      src: this.src,
      ok: this.ok,
      pending: this.isPending(),
      playing: this.isPlaying() && !this.isPending(),
      duration: this.buffer?.duration ?? null,
      startOffset: this.startOffset,
      context: this.context?.state ?? null,
      contextTime: this.context?.currentTime ?? null,
      sfxSet: this.sfxSet,
      sfxLoaded: this.sfxBuffers.size,
      sfxPlayed: this.sfxPlayed,
      useSongAudio,
      useSfx,
    };
  }
}

function defaultContextFactory() {
  return globalThis.AudioContext || globalThis.webkitAudioContext || null;
}

const SFX_KEY_LONG_END = 3;
const SFX_KEYS = ['just', 'great', 'good', 'long_end'];

function sfxKey(kind, grade) {
  if (kind === EVENT_KIND.hit) return Number.isInteger(grade) && grade >= 0 && grade < 3 ? grade : null;
  if (kind === EVENT_KIND.tailKeep) return SFX_KEY_LONG_END;
  if (kind === EVENT_KIND.pointKeep) return 0;
  return null;
}

function legacyKindCode(kind) {
  if (typeof kind === 'number') return kind;
  if (kind === 'hit') return EVENT_KIND.hit;
  if (kind === 'tail-keep') return EVENT_KIND.tailKeep;
  if (kind === 'point-keep') return EVENT_KIND.pointKeep;
  return -1;
}
