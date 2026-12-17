// DOM view for the viewer audio settings.
//
// AudioEngine owns decoded resources and playback sources. This module owns the settings controls
// and translates their values into the engine contract, while page callbacks retain playback state
// and status handling.

import { t } from './i18n.mjs';

const clamp = (value, lo, hi) => Math.min(hi, Math.max(lo, value));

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
    this.document = documentRef;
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
      this.audio.clear();
      this.controls.audioFile.value = '';
      this.onStatus('audio.temp_removed');
    });
    this.controls.audioOffset.addEventListener('change', () => {
      this.audio.setOffset((Number(this.controls.audioOffset.value) || 0) / 1000);
      const playback = this.getPlayback();
      if (!this.audio.hasBuffer()) {
        this.audio.resetSfxSchedule(playback.time, playback.playing, playback.speed);
        return;
      }
      if (playback.playing) this.audio.startAt(playback.time, playback.speed);
      else this.audio.stopSource();
      this.audio.resetSfxSchedule(playback.time, playback.playing, playback.speed);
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
