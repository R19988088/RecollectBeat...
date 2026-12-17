import assert from 'node:assert/strict';
import { AudioView } from '../www/audio-view.mjs';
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

console.log('viewer audio view tests passed');
