// DOM view for the viewer audio settings.
//
// AudioEngine owns decoded resources and playback sources. This module owns the settings controls
// and translates their values into the engine contract, while page callbacks retain playback state
// and status handling.

import { t } from './i18n.mjs';

const clamp = (value, lo, hi) => Math.min(hi, Math.max(lo, value));

export const AUDIO_OFFSET_MIN_MS = -300;
export const AUDIO_OFFSET_MAX_MS = 300;
export const AUDIO_OFFSET_KEY = 'recollectbeat.audioOffsetMs';

/** Integer milliseconds clamped to the shared ±300 range; invalid input falls back to 0. */
export function normalizeAudioOffsetMs(value) {
  const number = Number(value);
  if (!Number.isFinite(number)) return 0;
  return clamps(number, AUDIO_OFFSET_MIN_MS, AUDIO_OFFSET_MAX_MS);
}

function clamps(value, lo, hi) {
  return clamp(Math.round(value), lo, hi);
}

function defaultStorage() {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

export class AudioView {
  constructor({
    audio,
    catalog,
    controls,
    getPlayback,
    onSongAudioChange,
    onSfxChange,
    onAudioFile,
    onStatus,
    storage = defaultStorage(),
    onOffsetChange = () => {},
    documentRef = globalThis.document,
  }) {
    this.audio = audio;
    this.catalog = catalog;
    this.controls = controls;
    this.getPlayback = getPlayback;
    this.onSongAudioChange = onSongAudioChange;
    this.onSfxChange = onSfxChange;
    this.onAudioFile = onAudioFile;
    this.onStatus = onStatus;
    this.storage = storage;
    this.onOffsetChange = onOffsetChange;
    this.document = documentRef;
    this.offset = 0;
  }

  start() {
    let stored = null;
    try {
      stored = this.storage?.getItem?.(AUDIO_OFFSET_KEY) ?? null;
    } catch {
      stored = null;
    }
    return this.setOffsetMs(stored, { persist: true, source: 'storage' });
  }

  offsetMs() {
    return this.offset;
  }

  setOffsetMs(value, { persist = true, source = 'user' } = {}) {
    const ms = normalizeAudioOffsetMs(value);
    this.offset = ms;
    if (this.controls.audioOffset) this.controls.audioOffset.value = String(ms);
    if (persist) {
      try {
        this.storage?.setItem?.(AUDIO_OFFSET_KEY, String(ms));
      } catch {
        // Storage can be blocked in private or sandboxed contexts; the in-memory value stays.
      }
    }
    this.audio.setUserOffset(ms / 1000);
    const playback = this.getPlayback();
    if (this.audio.hasBuffer()) {
      if (playback.playing) this.audio.startAt(playback.time, playback.speed);
      else this.audio.stopSource();
    }
    this.audio.resetSfxSchedule(playback.time, playback.playing, playback.speed);
    this.onOffsetChange?.(ms, { source });
    return ms;
  }

  clear() {
    this.audio.clear();
    if (this.controls.audioFile) this.controls.audioFile.value = '';
  }

  bind() {
    this.controls.useSongAudio.addEventListener('change', () => {
      this.onSongAudioChange(this.controls.useSongAudio.checked);
    });
    this.controls.useSfx.addEventListener('change', () => {
      this.onSfxChange(this.controls.useSfx.checked);
    });
    this.controls.sfxSet.addEventListener('change', () => {
      this.loadSfxSet(this.controls.sfxSet.value);
    });
    this.controls.audioFile.addEventListener('change', () => {
      const file = this.controls.audioFile.files?.[0];
      if (file) this.onAudioFile(file);
    });
    this.controls.clearAudio.addEventListener('click', () => {
      this.clear();
      this.onStatus('audio.temp_removed');
    });
    this.controls.audioOffset.addEventListener('change', () => {
      this.setOffsetMs(this.controls.audioOffset.value, { persist: true, source: 'user' });
    });
    this.controls.audioOffsetReset?.addEventListener?.('click', () => {
      this.setOffsetMs(0, { persist: true, source: 'reset' });
    });
    this.controls.volume.addEventListener('input', () => {
      const value = Number(this.controls.volume.value) || 0;
      this.audio.setVolume(clamp(value / 100, 0, 1));
      this.controls.volumeValue.textContent = String(value);
    });
  }

  initializeHint() {
    this.controls.audioHint.textContent = t('audio.hint_default');
  }

  populateSfxSets() {
    const manifestReady = this.catalog?.source === 'arcade' || Boolean(this.catalog?.sfxManifest);
    if (!manifestReady) {
      // Before the library manifest arrives (or on an unindexed library) only refresh the hint;
      // toggling useSfx here would silence the session after the manifest loads.
      this.controls.audioHint.textContent = t('audio.hint_default');
      return;
    }
    const sets = Object.keys(this.catalog.sfxManifest?.sets || {});
    const select = this.controls.sfxSet;
    select.replaceChildren();
    for (const set of sets) {
      const option = this.document.createElement('option');
      option.value = set;
      option.textContent = set;
      select.appendChild(option);
    }
    if (sets.length === 0) {
      select.disabled = true;
      this.controls.useSfx.checked = false;
      this.controls.useSfx.disabled = true;
      this.controls.audioHint.textContent = t('audio.hint_no_sfx');
      this.onSfxChange(false);
      return;
    }
    select.disabled = false;
    this.controls.useSfx.disabled = false;
    this.controls.audioHint.textContent = t('audio.hint_default');
    if (!sets.includes(this.audio.sfxSetName())) {
      this.audio.setSfxSetName(sets.includes('default1') ? 'default1' : sets[0]);
    }
    select.value = this.audio.sfxSetName();
  }

  setSfxSet(name) {
    const set = String(name);
    this.controls.sfxSet.value = set;
    return this.loadSfxSet(set).then(() => this.audio.sfxCount());
  }

  loadSfxSet(set) {
    this.audio.clearSfx();
    return this.audio.loadSfxSet(set, this.catalog.sfxManifest?.sets?.[set]).then(() => {
      const playback = this.getPlayback();
      this.audio.resetSfxSchedule(playback.time, playback.playing, playback.speed);
    });
  }
}
