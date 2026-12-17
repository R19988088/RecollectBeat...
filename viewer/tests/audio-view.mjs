import assert from 'node:assert/strict';
import {
  AUDIO_OFFSET_KEY,
  AUDIO_OFFSET_MAX_MS,
  AUDIO_OFFSET_MIN_MS,
  AudioView,
  normalizeAudioOffsetMs,
} from '../www/audio-view.mjs';
import { t } from '../www/i18n.mjs';

function select() {
  return {
    value: '',
    disabled: false,
    options: [],
    replaceChildren() {
      this.options = [];
    },
    appendChild(option) {
      this.options.push(option);
    },
    addEventListener() {},
  };
}

const controls = {
  useSongAudio: { checked: true, addEventListener() {} },
  useSfx: { checked: true, disabled: false, addEventListener() {} },
  sfxSet: select(),
  audioFile: { files: [], value: '', addEventListener() {} },
  clearAudio: { addEventListener() {} },
  audioOffset: { value: '0', addEventListener() {} },
  volume: { value: '80', addEventListener() {} },
  volumeValue: { textContent: '' },
  audioHint: { textContent: '' },
};
const documentRef = {
  createElement() {
    return { value: '', textContent: '' };
  },
};
const audio = {
  currentSet: 'legacy',
  setName: null,
  loaded: null,
  sfxSetName() {
    return this.currentSet;
  },
  setSfxSetName(name) {
    this.currentSet = name;
    this.setName = name;
  },
  clearSfx() {},
  resetSfxSchedule() {},
  loadSfxSet(name, manifest) {
    this.loaded = { name, manifest };
    return Promise.resolve();
  },
  sfxCount() {
    return 3;
  },
};
let sfxEnabled;
const view = new AudioView({
  audio,
  catalog: { sfxManifest: { sets: { default1: { just: 'hit.ogg' }, alt: {} } } },
  controls,
  getPlayback: () => ({ time: 0, speed: 1, playing: false }),
  onSongAudioChange: () => {},
  onSfxChange: (enabled) => {
    sfxEnabled = enabled;
  },
  onAudioFile: () => {},
  onStatus: () => {},
  documentRef,
});

view.populateSfxSets();
assert.deepEqual(
  controls.sfxSet.options.map((option) => option.value),
  ['default1', 'alt'],
);
assert.equal(controls.sfxSet.value, 'default1');
assert.equal(audio.setName, 'default1');
assert.equal(controls.useSfx.disabled, false);

const loaded = await view.setSfxSet('alt');
assert.equal(loaded, 3);
assert.deepEqual(audio.loaded, { name: 'alt', manifest: {} });

const emptyControls = {
  ...controls,
  sfxSet: select(),
  useSfx: { checked: true, disabled: false, addEventListener() {} },
  audioHint: { textContent: '' },
};
const emptyView = new AudioView({
  audio,
  catalog: { sfxManifest: { sets: {} } },
  controls: emptyControls,
  getPlayback: () => ({ time: 0, speed: 1, playing: false }),
  onSongAudioChange: () => {},
  onSfxChange: (enabled) => {
    sfxEnabled = enabled;
  },
  onAudioFile: () => {},
  onStatus: () => {},
  documentRef,
});
emptyView.populateSfxSets();
assert.equal(emptyControls.useSfx.disabled, true);
assert.equal(emptyControls.useSfx.checked, false);
assert.equal(sfxEnabled, false);

// A language switch before the library manifest is ready must only refresh the hint.
const lazyCatalog = { source: '', sfxManifest: null };
const lazyControls = {
  ...emptyControls,
  sfxSet: select(),
  useSfx: { checked: true, disabled: false, addEventListener() {} },
  audioHint: { textContent: '' },
};
const lazySfxChanges = [];
const lazyView = new AudioView({
  audio,
  catalog: lazyCatalog,
  controls: lazyControls,
  getPlayback: () => ({ time: 0, speed: 1, playing: false }),
  onSongAudioChange: () => {},
  onSfxChange: (enabled) => lazySfxChanges.push(enabled),
  onAudioFile: () => {},
  onStatus: () => {},
  documentRef,
});
lazyView.populateSfxSets();
assert.equal(lazyControls.useSfx.checked, true);
assert.equal(lazyControls.useSfx.disabled, false);
assert.equal(lazyControls.audioHint.textContent, t('audio.hint_default'));
assert.deepEqual(lazySfxChanges, []);

lazyCatalog.source = 'arcade';
lazyCatalog.sfxManifest = { sets: { default1: {} } };
lazyView.populateSfxSets();
assert.equal(lazyControls.useSfx.checked, true);
assert.equal(lazyControls.useSfx.disabled, false);
assert.equal(lazyControls.sfxSet.value, 'default1');
assert.equal(lazyControls.audioHint.textContent, t('audio.hint_default'));
assert.deepEqual(lazySfxChanges, []);

function control(extra = {}) {
  const listeners = new Map();
  return {
    ...extra,
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    fire(type, event) {
      for (const fn of listeners.get(type) ?? []) fn(event);
    },
  };
}

function memoryStorage(initial = {}) {
  const data = new Map(Object.entries(initial).map(([k, v]) => [k, String(v)]));
  return {
    data,
    getItem(key) {
      return data.has(key) ? data.get(key) : null;
    },
    setItem(key, value) {
      data.set(key, String(value));
    },
  };
}

function offsetControls() {
  return {
    useSongAudio: control({ checked: true }),
    useSfx: control({ checked: true, disabled: false }),
    sfxSet: select(),
    audioFile: control({ files: [], value: '' }),
    clearAudio: control(),
    audioOffset: control({ value: '0' }),
    audioOffsetReset: control(),
    volume: control({ value: '80' }),
    volumeValue: { textContent: '' },
    audioHint: { textContent: '' },
  };
}

function offsetEngine({ buffer = true, playing = false } = {}) {
  const calls = [];
  const state = { buffer, playing, time: 2, speed: 1.5 };
  return {
    calls,
    state,
    hasBuffer: () => state.buffer,
    setUserOffset(value) {
      calls.push(['setUserOffset', value]);
    },
    startAt(time, speed) {
      calls.push(['startAt', time, speed]);
    },
    stopSource() {
      calls.push(['stopSource']);
    },
    resetSfxSchedule(time, playingValue, speed) {
      calls.push(['resetSfxSchedule', time, playingValue, speed]);
    },
    clear() {
      calls.push(['clear']);
    },
  };
}

function audioOffsetStorageAndControls() {
  assert.equal(AUDIO_OFFSET_MIN_MS, -300);
  assert.equal(AUDIO_OFFSET_MAX_MS, 300);
  assert.equal(AUDIO_OFFSET_KEY, 'recollectbeat.audioOffsetMs');
  assert.equal(normalizeAudioOffsetMs('123'), 123);
  assert.equal(normalizeAudioOffsetMs(12.6), 13);
  assert.equal(normalizeAudioOffsetMs('9999'), 300);
  assert.equal(normalizeAudioOffsetMs('-9999'), -300);
  assert.equal(normalizeAudioOffsetMs('bad'), 0);
  assert.equal(normalizeAudioOffsetMs(undefined), 0);
  assert.equal(normalizeAudioOffsetMs(null), 0);

  const storage = memoryStorage({ [AUDIO_OFFSET_KEY]: '123' });
  const engine = offsetEngine();
  const controls = offsetControls();
  const changes = [];
  const statuses = [];
  const view = new AudioView({
    audio: engine,
    catalog: { sfxManifest: { sets: {} } },
    controls,
    getPlayback: () => ({ ...engine.state }),
    onSongAudioChange() {},
    onSfxChange() {},
    onAudioFile() {},
    onStatus: (key) => statuses.push(key),
    storage,
    onOffsetChange: (ms, meta) => changes.push([ms, meta]),
    documentRef,
  });
  view.start();
  assert.equal(view.offsetMs(), 123);
  assert.equal(controls.audioOffset.value, '123');
  assert.equal(storage.data.get(AUDIO_OFFSET_KEY), '123');
  assert.deepEqual(engine.calls.shift(), ['setUserOffset', 0.123]);
  assert.deepEqual(engine.calls.shift(), ['stopSource']);
  assert.deepEqual(engine.calls.shift(), ['resetSfxSchedule', 2, false, 1.5]);
  assert.deepEqual(changes.at(-1), [123, { source: 'storage' }]);

  // Stored out-of-range and invalid values normalize on start.
  const clampedStorage = memoryStorage({ [AUDIO_OFFSET_KEY]: '9999' });
  const clampedView = new AudioView({
    audio: offsetEngine({ buffer: false }),
    catalog: { sfxManifest: { sets: {} } },
    controls: offsetControls(),
    getPlayback: () => ({ time: 0, speed: 1, playing: false }),
    onSongAudioChange() {},
    onSfxChange() {},
    onAudioFile() {},
    onStatus() {},
    storage: clampedStorage,
  });
  clampedView.start();
  assert.equal(clampedView.offsetMs(), 300);
  assert.equal(clampedStorage.data.get(AUDIO_OFFSET_KEY), '300');
  const invalidStorage = memoryStorage({ [AUDIO_OFFSET_KEY]: 'abc' });
  const invalidView = new AudioView({
    audio: offsetEngine({ buffer: false }),
    catalog: { sfxManifest: { sets: {} } },
    controls: offsetControls(),
    getPlayback: () => ({ time: 0, speed: 1, playing: false }),
    onSongAudioChange() {},
    onSfxChange() {},
    onAudioFile() {},
    onStatus() {},
    storage: invalidStorage,
  });
  invalidView.start();
  assert.equal(invalidView.offsetMs(), 0);
  assert.equal(invalidStorage.data.get(AUDIO_OFFSET_KEY), '0');

  view.bind();
  engine.calls.length = 0;
  controls.audioOffset.value = '1000';
  controls.audioOffset.fire('change');
  assert.equal(view.offsetMs(), 300);
  assert.equal(controls.audioOffset.value, '300');
  assert.equal(storage.data.get(AUDIO_OFFSET_KEY), '300');
  assert.deepEqual(engine.calls, [
    ['setUserOffset', 0.3],
    ['stopSource'],
    ['resetSfxSchedule', 2, false, 1.5],
  ]);
  assert.deepEqual(changes.at(-1), [300, { source: 'user' }]);

  engine.state.playing = true;
  engine.calls.length = 0;
  controls.audioOffset.value = '-9999';
  controls.audioOffset.fire('change');
  assert.equal(view.offsetMs(), -300);
  assert.deepEqual(engine.calls, [
    ['setUserOffset', -0.3],
    ['startAt', 2, 1.5],
    ['resetSfxSchedule', 2, true, 1.5],
  ]);

  engine.calls.length = 0;
  controls.audioOffsetReset.fire('click');
  assert.equal(view.offsetMs(), 0);
  assert.equal(controls.audioOffset.value, '0');
  assert.equal(storage.data.get(AUDIO_OFFSET_KEY), '0');
  assert.deepEqual(engine.calls, [
    ['setUserOffset', 0],
    ['startAt', 2, 1.5],
    ['resetSfxSchedule', 2, true, 1.5],
  ]);
  assert.deepEqual(changes.at(-1), [0, { source: 'reset' }]);

  // No buffer: offset still updates the engine and the SFX schedule, without source churn.
  engine.state.buffer = false;
  engine.calls.length = 0;
  view.setOffsetMs(42, { source: 'user' });
  assert.deepEqual(engine.calls, [
    ['setUserOffset', 0.042],
    ['resetSfxSchedule', 2, true, 1.5],
  ]);

  controls.audioFile.value = 'temp.ogg';
  controls.clearAudio.fire('click');
  assert.ok(engine.calls.some((call) => call[0] === 'clear'));
  assert.equal(controls.audioFile.value, '');
  assert.deepEqual(statuses, ['audio.temp_removed']);

  // Blocked storage falls back to the in-memory value.
  const blockedView = new AudioView({
    audio: offsetEngine({ buffer: false }),
    catalog: { sfxManifest: { sets: {} } },
    controls: offsetControls(),
    getPlayback: () => ({ time: 0, speed: 1, playing: false }),
    onSongAudioChange() {},
    onSfxChange() {},
    onAudioFile() {},
    onStatus() {},
    storage: {
      getItem() {
        throw new Error('blocked');
      },
      setItem() {
        throw new Error('blocked');
      },
    },
  });
  blockedView.start();
  assert.equal(blockedView.offsetMs(), 0);
  blockedView.setOffsetMs(50);
  assert.equal(blockedView.offsetMs(), 50);
}

audioOffsetStorageAndControls();
console.log('viewer audio view tests passed');
