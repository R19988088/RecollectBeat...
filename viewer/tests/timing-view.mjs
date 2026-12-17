import assert from 'node:assert/strict';
import { AUDIO_OFFSET_KEY, AudioView } from '../www/audio-view.mjs';
import { setLocale, t } from '../www/i18n.mjs';
import {
  SHOW_TIMING_KEY,
  TimingRunState,
  TimingView,
  formatTimingMs,
  normalizeShowTiming,
  suggestOffsetMs,
} from '../www/timing-view.mjs';

setLocale('zh-CN');

function timingSummary(overrides = {}) {
  return {
    samples: 3,
    min_samples: 50,
    last_ms: 16.6667,
    mean_ms: 8.3333,
    median_ms: 0,
    early: 1,
    on_time: 1,
    late: 1,
    ...overrides,
  };
}

function runStateRules() {
  const state = new TimingRunState();
  assert.deepEqual(state.snapshot(), {
    runStarted: false,
    runOffsetMs: null,
    contaminated: false,
    audioDriven: false,
    audioId: null,
    audioEnded: false,
    samplesAtEnd: null,
  });

  // Buffer events before the run starts are ignored.
  state.noteAudioEvent(
    { type: 'buffer', reason: 'decoded', resource: { id: 1, hasBuffer: true }, driving: true },
    { playing: false, stateTime: 0, samples: 0 },
  );
  assert.equal(state.audioId, null);
  assert.equal(state.audioDriven, false);

  state.contaminated = true;
  state.startNew({ offsetMs: 40, audioId: 7, driving: true });
  assert.deepEqual(state.snapshot(), {
    runStarted: true,
    runOffsetMs: 40,
    contaminated: false,
    audioDriven: true,
    audioId: 7,
    audioEnded: false,
    samplesAtEnd: null,
  });

  // resume keeps the baseline when nothing changed and contaminates on any change.
  state.resume({ offsetMs: 40, audioId: 7, driving: true });
  assert.equal(state.contaminated, false);
  state.resume({ offsetMs: 60, audioId: 7, driving: true });
  assert.equal(state.contaminated, true);
  assert.equal(state.runOffsetMs, 40, 'resume keeps the run baseline');
  assert.equal(state.audioDriven, true);

  const idChange = new TimingRunState();
  idChange.startNew({ offsetMs: 0, audioId: 1, driving: true });
  idChange.resume({ offsetMs: 0, audioId: 2, driving: true });
  assert.equal(idChange.contaminated, true);
  assert.equal(idChange.audioId, 2);

  const drivingChange = new TimingRunState();
  drivingChange.startNew({ offsetMs: 0, audioId: 1, driving: true });
  drivingChange.resume({ offsetMs: 0, audioId: 1, driving: false });
  assert.equal(drivingChange.contaminated, true);
  assert.equal(drivingChange.audioDriven, false);

  const freshResume = new TimingRunState();
  freshResume.resume({ offsetMs: 10, audioId: 3, driving: true });
  assert.equal(freshResume.runStarted, true);
  assert.equal(freshResume.runOffsetMs, 10);
  assert.equal(freshResume.contaminated, false);

  // Offset changes contaminate only live runs, against the run baseline.
  const live = new TimingRunState();
  live.startNew({ offsetMs: 40, audioId: 1, driving: true });
  live.noteOffsetChange(40, { live: true });
  assert.equal(live.contaminated, false);
  live.noteOffsetChange(80, { live: false });
  assert.equal(live.contaminated, false);
  live.noteOffsetChange(80, { live: true });
  assert.equal(live.contaminated, true);

  const idle = new TimingRunState();
  idle.noteOffsetChange(80, { live: true });
  assert.equal(idle.contaminated, false);

  // Buffer / clear mid-run change identity, contaminate and update audioDriven.
  const audio = new TimingRunState();
  audio.startNew({ offsetMs: 0, audioId: 1, driving: true });
  audio.noteAudioEvent(
    { type: 'buffer', reason: 'decoded', resource: { id: 1, hasBuffer: true }, driving: true },
    { playing: true, stateTime: 1, samples: 0 },
  );
  assert.equal(audio.contaminated, false, 'same buffer identity does not contaminate');
  audio.noteAudioEvent(
    { type: 'buffer', reason: 'decoded', resource: { id: 2, hasBuffer: true }, driving: true },
    { playing: true, stateTime: 1, samples: 0 },
  );
  assert.equal(audio.contaminated, true);
  assert.equal(audio.audioId, 2);
  assert.equal(audio.audioDriven, true);

  const cleared = new TimingRunState();
  cleared.startNew({ offsetMs: 0, audioId: 2, driving: true });
  cleared.noteAudioEvent(
    { type: 'clear', resource: { id: 3, hasBuffer: false }, driving: false },
    { playing: true, stateTime: 1, samples: 0 },
  );
  assert.equal(cleared.contaminated, true);
  assert.equal(cleared.audioId, 3);
  assert.equal(cleared.audioDriven, false);

  // Restart / stopped source events are legal transport changes and never contaminate.
  const legal = new TimingRunState();
  legal.startNew({ offsetMs: 0, audioId: 1, driving: true });
  for (const reason of ['restart', 'stopped']) {
    legal.noteAudioEvent(
      { type: 'source', reason, resource: { id: 1, endChartTime: 3 }, driving: false },
      { playing: true, stateTime: 1, samples: 0 },
    );
    assert.equal(legal.contaminated, false, `${reason} must not contaminate`);
    assert.equal(legal.audioDriven, true);
  }

  // Natural audio end near the buffer end is a clean end; early end is contamination.
  const natural = new TimingRunState();
  natural.startNew({ offsetMs: 0, audioId: 1, driving: true });
  natural.noteAudioEvent(
    { type: 'source', reason: 'natural', resource: { id: 1, endChartTime: 3 }, driving: false },
    { playing: true, stateTime: 2.75, samples: 12 },
  );
  assert.equal(natural.audioEnded, true);
  assert.equal(natural.samplesAtEnd, 12);
  assert.equal(natural.contaminated, false);
  assert.equal(natural.audioDriven, true);

  // Pausing and resuming at the tail after a clean natural end has no source to restart;
  // the expected driving=false must not turn the run into mixed_offset/no_audio.
  const endedResume = new TimingRunState();
  endedResume.startNew({ offsetMs: 40, audioId: 1, driving: true });
  endedResume.noteAudioEvent(
    { type: 'source', reason: 'natural', resource: { id: 1, endChartTime: 3 }, driving: false },
    { playing: true, stateTime: 2.9, samples: 12 },
  );
  endedResume.resume({ offsetMs: 40, audioId: 1, driving: false });
  assert.equal(endedResume.contaminated, false, 'tail resume after natural end stays clean');
  assert.equal(endedResume.audioDriven, true, 'natural end keeps audioDriven across resume');

  const earlyEnd = new TimingRunState();
  earlyEnd.startNew({ offsetMs: 0, audioId: 1, driving: true });
  earlyEnd.noteAudioEvent(
    { type: 'source', reason: 'natural', resource: { id: 1, endChartTime: 3 }, driving: false },
    { playing: true, stateTime: 2.0, samples: 4 },
  );
  assert.equal(earlyEnd.contaminated, true);
  assert.equal(earlyEnd.audioDriven, false);
  assert.equal(earlyEnd.audioEnded, false);

  // Samples observed after the natural end: same count stays clean, new hits disable calibration.
  natural.observeSamples(12);
  natural.observeSamples(11);
  assert.equal(natural.contaminated, false);
  natural.observeSamples(13);
  assert.equal(natural.contaminated, true);
  assert.equal(natural.audioDriven, false);

  const beforeEnd = new TimingRunState();
  beforeEnd.startNew({ offsetMs: 0, audioId: 1, driving: true });
  beforeEnd.observeSamples(99);
  assert.equal(beforeEnd.contaminated, false);

  // Context state changes contaminate only while the transport is actually playing.
  const contextPlaying = new TimingRunState();
  contextPlaying.startNew({ offsetMs: 0, audioId: 1, driving: true });
  contextPlaying.noteAudioEvent(
    { type: 'context', reason: 'statechange', driving: false },
    { playing: true, stateTime: 1, samples: 0 },
  );
  assert.equal(contextPlaying.contaminated, true);
  assert.equal(contextPlaying.audioDriven, false);

  const contextPaused = new TimingRunState();
  contextPaused.startNew({ offsetMs: 0, audioId: 1, driving: true });
  contextPaused.noteAudioEvent(
    { type: 'context', reason: 'statechange', driving: false },
    { playing: false, stateTime: 1, samples: 0 },
  );
  assert.equal(contextPaused.contaminated, false);
  assert.equal(contextPaused.audioDriven, true);

  // Clock check catches a suspended context before the audio end; after a natural end it is clean.
  const clock = new TimingRunState();
  clock.startNew({ offsetMs: 0, audioId: 1, driving: true });
  clock.noteAudioEvent(
    { type: 'clock', resource: { id: 1, endChartTime: 3 }, driving: false },
    { playing: true, stateTime: 1, samples: 0 },
  );
  assert.equal(clock.contaminated, true);
  assert.equal(clock.audioDriven, false);

  const endedClock = new TimingRunState();
  endedClock.startNew({ offsetMs: 0, audioId: 1, driving: true });
  endedClock.noteAudioEvent(
    { type: 'source', reason: 'natural', resource: { id: 1, endChartTime: 3 }, driving: false },
    { playing: true, stateTime: 2.9, samples: 10 },
  );
  endedClock.noteAudioEvent(
    { type: 'clock', resource: { id: 1, endChartTime: 3 }, driving: false },
    { playing: true, stateTime: 3.1, samples: 10 },
  );
  assert.equal(endedClock.contaminated, false);
  assert.equal(endedClock.audioDriven, true);
}

function memoryStorage(initial = {}) {
  const data = new Map(Object.entries(initial));
  const writes = [];
  return {
    data,
    writes,
    getItem(key) {
      return data.has(key) ? data.get(key) : null;
    },
    setItem(key, value) {
      writes.push([key, String(value)]);
      data.set(key, String(value));
    },
  };
}

function element({ hidden = false, text = '', checked = false } = {}) {
  const classes = new Set(hidden ? ['hidden'] : []);
  const listeners = new Map();
  let textContent = text;
  return {
    disabled: false,
    checked,
    get textContent() {
      return textContent;
    },
    set textContent(value) {
      textContent = String(value);
    },
    classList: {
      contains(name) {
        return classes.has(name);
      },
      add(name) {
        classes.add(name);
      },
      remove(name) {
        classes.delete(name);
      },
      toggle(name, enabled) {
        if (enabled) classes.add(name);
        else classes.delete(name);
      },
    },
    addEventListener(type, fn) {
      if (!listeners.has(type)) listeners.set(type, []);
      listeners.get(type).push(fn);
    },
    fire(type) {
      for (const fn of listeners.get(type) ?? []) fn();
    },
  };
}

function makeHarness({ storage = memoryStorage(), runStarted = true, calibration = null, offset = 0, runOffset = 0 } = {}) {
  const controls = {
    hudTiming: element({ hidden: true }),
    showTiming: element({ checked: true }),
    calibrationBody: element({ hidden: true }),
    calibrationStatus: element(),
    calibrationSuggestion: element({ hidden: true }),
    applySuggestion: element({ hidden: true }),
    dismissSuggestion: element({ hidden: true }),
  };
  const runtime = {
    offset,
    runOffset,
    calibration,
    runStarted,
    applied: [],
    showChanges: [],
  };
  const view = new TimingView({
    controls,
    storage,
    getOffsetMs: () => runtime.offset,
    getRunOffsetMs: () => runtime.runOffset,
    getCalibration: () => runtime.calibration,
    getRunStarted: () => runtime.runStarted,
    onApplyOffset: (ms) => {
      runtime.applied.push(ms);
      runtime.offset = ms;
    },
    onShowTimingChange: (enabled, meta) => runtime.showChanges.push([enabled, meta]),
  });
  view.bind();
  return { controls, runtime, storage, view };
}

function visible(element) {
  return !element.classList.contains('hidden');
}

function viewRules() {
  assert.equal(SHOW_TIMING_KEY, 'recollectbeat.showTiming');
  assert.equal(normalizeShowTiming(undefined), true);
  assert.equal(normalizeShowTiming('false'), false);
  assert.equal(normalizeShowTiming(false), false);
  assert.equal(normalizeShowTiming('0'), false);
  assert.equal(normalizeShowTiming('true'), true);
  assert.equal(normalizeShowTiming('1'), true);
  assert.equal(normalizeShowTiming('bogus'), true);

  assert.equal(formatTimingMs(null), '—');
  assert.equal(formatTimingMs(0), '0.0');
  assert.equal(formatTimingMs(-0), '0.0');
  assert.equal(formatTimingMs(16.6667), '+16.7');
  assert.equal(formatTimingMs(-16.6667), '-16.7');
  assert.equal(formatTimingMs(0.04), '0.0');

  assert.equal(suggestOffsetMs({ status: 'ready', delta_ms: 17 }, 40), 57);
  assert.equal(suggestOffsetMs({ status: 'ready', delta_ms: 20 }, 300), 300);
  assert.equal(suggestOffsetMs({ status: 'ready', delta_ms: -20 }, -300), -300);
  assert.equal(suggestOffsetMs({ status: 'ready', delta_ms: 17 }, null), null);
  assert.equal(suggestOffsetMs({ status: 'insufficient' }, 40), null);
  assert.equal(suggestOffsetMs(null, 40), null);

  // start() restores persisted showTiming and does not rewrite storage.
  const storage = memoryStorage({ [SHOW_TIMING_KEY]: 'false' });
  const harness = makeHarness({ storage });
  harness.view.start();
  assert.equal(harness.view.showTiming, false);
  assert.equal(harness.controls.showTiming.checked, false);
  assert.equal(storage.writes.length, 0, 'start only reads storage');
  assert.equal(harness.runtime.showChanges.length, 1);
  assert.deepEqual(harness.runtime.showChanges[0], [false, { source: 'storage' }]);

  // A missing key defaults to true.
  const missing = makeHarness({ storage: memoryStorage() });
  missing.view.start();
  assert.equal(missing.view.showTiming, true);
  assert.equal(missing.controls.showTiming.checked, true);

  // Bind writes the preference and invokes the callback; updateHud hides both elements.
  missing.controls.showTiming.checked = false;
  missing.controls.showTiming.fire('change');
  assert.equal(missing.view.showTiming, false);
  assert.equal(missing.storage.data.get(SHOW_TIMING_KEY), 'false');
  assert.deepEqual(missing.runtime.showChanges.at(-1), [false, { source: 'user' }]);

  const hud = {
    loaded: true,
    options: { mode: 'game' },
    timing: timingSummary(),
  };
  const loaded = { name: 'x' };
  const gameTiming = timingSummary();

  // Hidden cases: not loaded, no hud, non-game mode, showTiming off.
  const base = makeHarness({ calibration: { status: 'insufficient' } });
  base.view.start();
  base.view.updateHud({ hud, loaded: false, playing: false, timing: gameTiming });
  assert.equal(visible(base.controls.hudTiming), false);
  assert.equal(visible(base.controls.calibrationBody), false);
  assert.equal(base.controls.calibrationStatus.textContent, '');
  base.view.updateHud({ hud: null, loaded, playing: false, timing: gameTiming });
  assert.equal(visible(base.controls.calibrationBody), false);
  base.view.updateHud({ hud: { ...hud, options: { mode: 'auto' } }, loaded, playing: false, timing: gameTiming });
  assert.equal(visible(base.controls.hudTiming), false);
  assert.equal(visible(base.controls.calibrationBody), false);

  // runStarted false shows calibration_empty and no Apply.
  base.runtime.runStarted = false;
  base.view.updateHud({ hud, loaded, playing: false, timing: gameTiming });
  assert.equal(visible(base.controls.calibrationBody), true);
  assert.equal(visible(base.controls.hudTiming), false);
  assert.equal(base.controls.calibrationStatus.textContent, t('timing.calibration_empty'));
  assert.equal(visible(base.controls.calibrationSuggestion), false);
  assert.equal(visible(base.controls.applySuggestion), false);
  assert.equal(visible(base.controls.dismissSuggestion), false);

  // runStarted true but timing missing also shows calibration_empty.
  base.runtime.runStarted = true;
  base.view.updateHud({ hud, loaded, playing: false, timing: null });
  assert.equal(base.controls.calibrationStatus.textContent, t('timing.calibration_empty'));
  assert.equal(visible(base.controls.applySuggestion), false);

  // Insufficient: HUD and summary render, reason shown, no Apply.
  base.runtime.calibration = { status: 'insufficient' };
  base.view.updateHud({ hud, loaded, playing: false, timing: gameTiming });
  assert.equal(visible(base.controls.hudTiming), true);
  assert.equal(
    base.controls.hudTiming.textContent,
    t('timing.hud', {
      last: formatTimingMs(gameTiming.last_ms),
      mean: formatTimingMs(gameTiming.mean_ms),
      samples: gameTiming.samples,
    }),
  );
  assert.equal(
    base.controls.calibrationStatus.textContent,
    t('timing.calibration_summary', {
      mean: formatTimingMs(gameTiming.mean_ms),
      median: formatTimingMs(gameTiming.median_ms),
      early: gameTiming.early,
      on_time: gameTiming.on_time,
      late: gameTiming.late,
      samples: gameTiming.samples,
    }),
  );
  assert.equal(
    base.controls.calibrationSuggestion.textContent,
    t('timing.calibration_short', { samples: gameTiming.samples, min: gameTiming.min_samples }),
  );
  assert.equal(visible(base.controls.calibrationSuggestion), true);
  assert.equal(visible(base.controls.applySuggestion), false);
  assert.equal(visible(base.controls.dismissSuggestion), false);

  // Zero samples uses the empty HUD key and still shows the short-sample reason.
  base.view.updateHud({ hud, loaded, playing: false, timing: timingSummary({ samples: 0 }) });
  assert.equal(base.controls.hudTiming.textContent, t('timing.hud_empty'));
  assert.equal(base.controls.calibrationSuggestion.textContent, t('timing.calibration_short', { samples: 0, min: 50 }));

  // Summary-only fallback when HUD lacks last_ms but has samples.
  base.view.updateHud({ hud, loaded, playing: false, timing: timingSummary({ last_ms: null }) });
  assert.equal(
    base.controls.hudTiming.textContent,
    t('timing.hud_summary', {
      mean: formatTimingMs(gameTiming.mean_ms),
      median: formatTimingMs(gameTiming.median_ms),
      samples: gameTiming.samples,
    }),
  );

  // no_audio / mixed_offset reasons; no Apply.
  for (const [status, key] of [
    ['no_audio', 'timing.calibration_no_audio'],
    ['mixed_offset', 'timing.calibration_mixed_offset'],
  ]) {
    base.runtime.calibration = { status };
    base.view.updateHud({ hud, loaded, playing: false, timing: gameTiming });
    assert.equal(base.controls.calibrationSuggestion.textContent, t(key));
    assert.equal(visible(base.controls.calibrationSuggestion), true);
    assert.equal(visible(base.controls.applySuggestion), false);
  }

  // Unknown status or missing calibration hides suggestions and Apply.
  for (const calibration of [null, { status: 'mystery' }]) {
    base.runtime.calibration = calibration;
    base.view.updateHud({ hud, loaded, playing: false, timing: gameTiming });
    assert.equal(base.controls.calibrationStatus.textContent !== '', true);
    assert.equal(visible(base.controls.calibrationSuggestion), false);
    assert.equal(visible(base.controls.applySuggestion), false);
    assert.equal(visible(base.controls.dismissSuggestion), false);
  }

  // Ready state priority and Apply clamp.
  const readyTiming = timingSummary({ samples: 60, late: 60, early: 0, on_time: 0 });
  const ready = makeHarness({
    calibration: { status: 'ready', delta_ms: 17 },
    runOffset: 40,
    offset: 0,
  });
  ready.view.start();
  ready.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(
    ready.controls.calibrationSuggestion.textContent,
    t('timing.calibration_ready', { suggested: 57, current: 0 }),
  );
  assert.equal(visible(ready.controls.applySuggestion), true);
  assert.equal(ready.controls.applySuggestion.disabled, false);
  assert.equal(visible(ready.controls.dismissSuggestion), true);

  ready.controls.applySuggestion.fire('click');
  assert.deepEqual(ready.runtime.applied, [57]);
  assert.equal(ready.runtime.offset, 57);
  assert.equal(
    ready.controls.calibrationSuggestion.textContent,
    t('timing.calibration_applied', { offset: 57 }),
  );
  assert.equal(visible(ready.controls.applySuggestion), false);
  assert.equal(visible(ready.controls.dismissSuggestion), false);

  // Applied wins over ignored when target == current.
  ready.view.ignored = true;
  ready.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(
    ready.controls.calibrationSuggestion.textContent,
    t('timing.calibration_applied', { offset: 57 }),
  );

  // resetRun clears applied/ignored so a fresh calibration can be offered.
  ready.view.resetRun();
  ready.runtime.offset = 0;
  ready.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(visible(ready.controls.applySuggestion), true);

  // Dismiss hides the suggestion for the current run only.
  ready.controls.dismissSuggestion.fire('click');
  assert.equal(ready.view.ignored, true);
  assert.equal(visible(ready.controls.calibrationSuggestion), false);
  assert.equal(visible(ready.controls.applySuggestion), false);
  ready.view.resetRun();
  ready.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(visible(ready.controls.applySuggestion), true);

  // Clamp at +300 when the raw suggestion is out of range.
  const clamped = makeHarness({
    calibration: { status: 'ready', delta_ms: 17 },
    runOffset: 295,
    offset: 0,
  });
  clamped.view.start();
  clamped.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(
    clamped.controls.calibrationSuggestion.textContent,
    t('timing.calibration_ready', { suggested: 300, current: 0 }),
  );
  clamped.controls.applySuggestion.fire('click');
  assert.deepEqual(clamped.runtime.applied, [300]);

  // Limited (raw out of range, target == current) renders before OK.
  const limited = makeHarness({
    calibration: { status: 'ready', delta_ms: 17 },
    runOffset: 300,
    offset: 300,
  });
  limited.view.start();
  limited.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(
    limited.controls.calibrationSuggestion.textContent,
    t('timing.calibration_limited', { suggested: 317 }),
  );
  assert.equal(visible(limited.controls.applySuggestion), false);

  // OK requires target == current; delta 0 with a stale setting still offers the baseline.
  const ok = makeHarness({
    calibration: { status: 'ready', delta_ms: 17 },
    runOffset: 40,
    offset: 57,
  });
  ok.view.start();
  ok.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(ok.controls.calibrationSuggestion.textContent, t('timing.calibration_ok'));
  assert.equal(visible(ok.controls.applySuggestion), false);

  const zeroDelta = makeHarness({
    calibration: { status: 'ready', delta_ms: 0 },
    runOffset: 100,
    offset: 50,
  });
  zeroDelta.view.start();
  zeroDelta.view.updateHud({ hud, loaded, playing: true, timing: readyTiming });
  assert.equal(
    zeroDelta.controls.calibrationSuggestion.textContent,
    t('timing.calibration_ready', { suggested: 100, current: 50 }),
  );
  assert.equal(visible(zeroDelta.controls.applySuggestion), true);

  // refreshLocalized re-translates the current dynamic copy.
  setLocale('en');
  ok.view.refreshLocalized();
  assert.equal(ok.controls.calibrationSuggestion.textContent, t('timing.calibration_ok', {}, 'en'));
  assert.equal(ok.controls.applySuggestion.textContent, t('timing.calibration_apply', {}, 'en'));
  setLocale('zh-CN');

  // showTiming off hides both HUD and calibration body during an update.
  ready.view.setShowTiming(false);
  assert.equal(visible(ready.controls.hudTiming), false);
  assert.equal(visible(ready.controls.calibrationBody), false);
  ready.view.setShowTiming(true);
  assert.equal(visible(ready.controls.calibrationBody), true);
}

function calibrationApplyIntegration(playing) {
  const storage = memoryStorage();
  const controls = {
    useSongAudio: element({ checked: true }),
    useSfx: element({ checked: true, disabled: false }),
    sfxSet: element({ value: 'default1' }),
    audioFile: element({ files: [], value: '' }),
    clearAudio: element(),
    audioOffset: element({ value: '0' }),
    audioOffsetReset: element(),
    volume: element({ value: '80' }),
    volumeValue: { textContent: '' },
    audioHint: { textContent: '' },
  };
  const timingControls = {
    hudTiming: element({ hidden: true }),
    showTiming: element({ checked: true }),
    calibrationBody: element(),
    calibrationStatus: element(),
    calibrationSuggestion: element({ hidden: true }),
    applySuggestion: element({ hidden: true }),
    dismissSuggestion: element({ hidden: true }),
  };
  const engine = {
    playing,
    calls: [],
    hasBuffer: () => true,
    setUserOffset(value) {
      this.calls.push(['setUserOffset', value]);
    },
    startAt() {
      this.calls.push(['startAt']);
    },
    stopSource() {
      this.calls.push(['stopSource']);
    },
    resetSfxSchedule() {},
    clear() {},
  };
  const runState = new TimingRunState();
  runState.startNew({ offsetMs: 0, audioId: 1, driving: true });
  const hud = { loaded: true, options: { mode: 'game' } };
  const timing = timingSummary({ samples: 60, late: 60, early: 0, on_time: 0 });
  let timingView;
  const audioView = new AudioView({
    audio: engine,
    catalog: { sfxManifest: { sets: {} } },
    controls,
    getPlayback: () => ({ time: 1, speed: 1, playing: engine.playing }),
    onSongAudioChange() {},
    onSfxChange() {},
    onAudioFile() {},
    onStatus() {},
    storage,
    onOffsetChange: (ms) => {
      // Mirrors main.js: any live offset change against the baseline contaminates the run;
      // TimingView still confirms the explicit Apply locally until the offset changes again.
      runState.noteOffsetChange(ms, {
        live: runState.runStarted && (engine.playing || true),
      });
      timingView.updateHud({ hud, loaded: {}, playing: engine.playing, timing });
    },
    documentRef: { createElement: () => ({ value: '', textContent: '' }) },
  });
  timingView = new TimingView({
    controls: timingControls,
    storage,
    getOffsetMs: () => audioView.offsetMs(),
    getRunOffsetMs: () => runState.runOffsetMs,
    getCalibration: () =>
      runState.contaminated
        ? { status: 'mixed_offset' }
        : runState.audioDriven
          ? { status: 'ready', delta_ms: 17 }
          : { status: 'no_audio' },
    getRunStarted: () => runState.runStarted,
    onApplyOffset: (ms) => audioView.setOffsetMs(ms, { source: 'calibration' }),
  });
  audioView.start();
  timingView.start();
  audioView.bind();
  timingView.bind();
  timingView.updateHud({ hud, loaded: {}, playing: engine.playing, timing });
  assert.equal(
    timingControls.calibrationSuggestion.textContent,
    t('timing.calibration_ready', { suggested: 17, current: 0 }),
  );
  assert.equal(visible(timingControls.applySuggestion), true);

  timingControls.applySuggestion.fire('click');
  assert.equal(audioView.offsetMs(), 17);
  assert.equal(controls.audioOffset.value, '17');
  assert.equal(storage.data.get(AUDIO_OFFSET_KEY), '17');
  assert.ok(engine.calls.some((call) => call[0] === 'setUserOffset' && call[1] === 0.017));
  assert.equal(
    runState.contaminated,
    true,
    `a live offset change contaminates the ${playing ? 'playing' : 'paused'} run's mixed samples`,
  );
  assert.equal(
    timingControls.calibrationSuggestion.textContent,
    t('timing.calibration_applied', { offset: 17 }),
  );
  assert.equal(visible(timingControls.applySuggestion), false);
  assert.equal(visible(timingControls.dismissSuggestion), false);

  // Further hits under the new offset stay mixed_offset: no misleading new suggestion appears.
  timingView.updateHud({
    hud,
    loaded: {},
    playing: engine.playing,
    timing: timingSummary({
      samples: 51,
      last_ms: 0,
      mean_ms: -16.3,
      median_ms: -16.6667,
      early: 50,
      on_time: 1,
      late: 0,
    }),
  });
  assert.equal(
    timingControls.calibrationSuggestion.textContent,
    t('timing.calibration_applied', { offset: 17 }),
    'mixed samples must not produce a new calibration suggestion',
  );
  assert.equal(visible(timingControls.applySuggestion), false);

  if (!playing) {
    // Resuming at the applied offset remains mixed_offset, with the Apply confirmation visible.
    engine.playing = true;
    runState.resume({
      offsetMs: audioView.offsetMs(),
      audioId: runState.audioId,
      driving: true,
    });
    timingView.updateHud({ hud, loaded: {}, playing: true, timing });
    assert.equal(runState.contaminated, true, 'resume keeps the mixed_offset run disabled');
    assert.equal(
      timingControls.calibrationSuggestion.textContent,
      t('timing.calibration_applied', { offset: 17 }),
    );
    assert.equal(visible(timingControls.applySuggestion), false);
  }

  // A later manual offset change still contaminates the same run, including from paused state.
  controls.audioOffset.value = '50';
  controls.audioOffset.fire('change');
  assert.equal(runState.contaminated, true);
  assert.equal(
    timingControls.calibrationSuggestion.textContent,
    t('timing.calibration_mixed_offset'),
  );
  assert.equal(visible(timingControls.applySuggestion), false);
}

function calibrationApplyRules() {
  calibrationApplyIntegration(true);
  calibrationApplyIntegration(false);
}

runStateRules();
viewRules();
calibrationApplyRules();
console.log('viewer timing view tests passed');
