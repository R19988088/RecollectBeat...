import assert from 'node:assert/strict';
import { errorText, formatClock, formatTime, PlaybackView } from '../www/playback-view.mjs';

assert.equal(formatTime(-0.125), '-00:00.125');
assert.equal(formatTime(65.432), '01:05.432');
assert.equal(formatClock(-0.125), '-0:00.13');
assert.equal(formatClock(65.432), '1:05.43');
assert.equal(errorText(new Error('first line\nsecond line')), 'first line');
assert.equal(errorText('plain'), 'plain');

function control({ text = '', disabled = false, classes = [] } = {}) {
  let textContent = text;
  let disabledValue = disabled;
  const classSet = new Set(classes);
  const attributes = new Map();
  const writes = {
    text: 0,
    disabled: 0,
    classToggles: new Map(),
    attributes: new Map(),
  };

  return {
    writes,
    get textContent() {
      return textContent;
    },
    set textContent(value) {
      textContent = String(value);
      writes.text += 1;
    },
    get disabled() {
      return disabledValue;
    },
    set disabled(value) {
      disabledValue = Boolean(value);
      writes.disabled += 1;
    },
    classList: {
      contains(name) {
        return classSet.has(name);
      },
      toggle(name, enabled) {
        writes.classToggles.set(name, (writes.classToggles.get(name) ?? 0) + 1);
        if (enabled) classSet.add(name);
        else classSet.delete(name);
      },
      add(name) {
        if (classSet.has(name)) return;
        writes.classToggles.set(name, (writes.classToggles.get(name) ?? 0) + 1);
        classSet.add(name);
      },
    },
    setAttribute(name, value) {
      attributes.set(name, String(value));
      writes.attributes.set(name, (writes.attributes.get(name) ?? 0) + 1);
    },
    getAttribute(name) {
      return attributes.has(name) ? attributes.get(name) : null;
    },
  };
}

function writeSnapshot(element) {
  return {
    text: element.writes.text,
    disabled: element.writes.disabled,
    classToggles: Object.fromEntries(element.writes.classToggles),
    attributes: Object.fromEntries(element.writes.attributes),
  };
}

const elements = {
  empty: control(),
  playPause: control(),
  restart: control(),
  stop: control(),
  abLoop: control(),
  timeLabel: control(),
  timelineStats: control(),
  showOpponent: control(),
  runToEnd: control(),
  modeBadge: control(),
  modeHint: control(),
  trackTitle: control(),
  trackSub: control(),
  hudTrack: control(),
  hudFps: control(),
  hudTime: control(),
  hudSub: control(),
  hudNotes: control(),
  hash: control(),
  events: control(),
  status: control({ classes: ['hidden'] }),
};
let statusTimer = 0;
const view = new PlaybackView({
  elements,
  diffNames: { h: 'HARD' },
  windowRef: {
    clearTimeout() {},
    setTimeout() {
      statusTimer += 1;
      return statusTimer;
    },
  },
});

const idle = {
  loaded: true,
  playing: false,
  time: 0,
  end: 1,
  density: null,
  ab: { a: null, b: null },
};
view.updateTransport(idle);
assert.equal(elements.empty.classList.contains('hidden'), true);
assert.equal(elements.playPause.disabled, false);
assert.equal(elements.playPause.textContent, '▶');
assert.equal(elements.playPause.getAttribute('aria-label'), '播放');
assert.equal(elements.abLoop.classList.contains('on'), false);
assert.equal(elements.timeLabel.textContent, '0:00.00 / 0:01.00');
assert.equal(elements.timelineStats.textContent, '—');

const transportWrites = {
  empty: writeSnapshot(elements.empty),
  playPause: writeSnapshot(elements.playPause),
  restart: writeSnapshot(elements.restart),
  stop: writeSnapshot(elements.stop),
  abLoop: writeSnapshot(elements.abLoop),
  timeLabel: writeSnapshot(elements.timeLabel),
  timelineStats: writeSnapshot(elements.timelineStats),
};
view.updateTransport(idle);
assert.deepEqual(writeSnapshot(elements.empty), transportWrites.empty);
assert.deepEqual(writeSnapshot(elements.playPause), transportWrites.playPause);
assert.deepEqual(writeSnapshot(elements.restart), transportWrites.restart);
assert.deepEqual(writeSnapshot(elements.stop), transportWrites.stop);
assert.deepEqual(writeSnapshot(elements.abLoop), transportWrites.abLoop);
assert.deepEqual(writeSnapshot(elements.timeLabel), transportWrites.timeLabel);
assert.deepEqual(writeSnapshot(elements.timelineStats), transportWrites.timelineStats);

view.updateTransport({ ...idle, loaded: false });
assert.equal(elements.empty.classList.contains('hidden'), false);
assert.equal(elements.playPause.disabled, true);
assert.equal(elements.restart.disabled, true);
assert.equal(elements.stop.disabled, true);
assert.equal(elements.abLoop.disabled, true);
const unloadedWrites = writeSnapshot(elements.playPause);
view.updateTransport({ ...idle, loaded: false });
assert.deepEqual(writeSnapshot(elements.playPause), unloadedWrites);

// Audio pending blocks only the play button; other transport controls stay usable.
view.updateTransport({ ...idle, canPlay: false });
assert.equal(elements.empty.classList.contains('hidden'), true);
assert.equal(elements.playPause.disabled, true);
assert.equal(elements.restart.disabled, false);
assert.equal(elements.stop.disabled, false);
assert.equal(elements.abLoop.disabled, false);
view.updateTransport({ ...idle, canPlay: false });
assert.equal(elements.playPause.disabled, true);
view.updateTransport({ ...idle, canPlay: true });
assert.equal(elements.playPause.disabled, false);

view.updateTransport({ ...idle, playing: true, time: 0.5, ab: { a: 0.1, b: 0.9 } });
assert.equal(elements.playPause.textContent, '❚❚');
assert.equal(elements.playPause.getAttribute('aria-label'), '暂停');
assert.equal(elements.playPause.writes.text, 2, 'only the changed play glyph is written');
assert.equal(elements.playPause.writes.attributes.get('aria-label'), 2);
assert.equal(elements.abLoop.classList.contains('on'), true);
assert.equal(elements.abLoop.writes.classToggles.get('on'), 1);
assert.equal(elements.timeLabel.textContent, '0:00.50 / 0:01.00');

const hud = {
  loaded: true,
  frame: 120,
  bpm: 128,
  visible: { local: 3, opponent: 2 },
  hash: 'abc123',
  game: { events: 9 },
  options: { mode: 'auto' },
};
const timeLabelWrites = elements.timeLabel.writes.text;
view.updateHud({
  hud,
  loaded: {},
  playing: true,
  time: 0.75,
  end: 1,
  density: null,
  ab: { a: 0.1, b: 0.9 },
});
assert.equal(elements.timeLabel.writes.text, timeLabelWrites + 1, 'updateHud writes timeLabel once');
assert.equal(elements.timeLabel.textContent, '0:00.75 / 0:01.00');
assert.equal(elements.hudTime.textContent, '00:00.750');
assert.equal(elements.hudSub.textContent, '第 120 帧 · BPM 128.00 · 播放中');
assert.equal(elements.hudNotes.textContent, '可见 5');
assert.equal(elements.hash.textContent, 'abc123');
assert.equal(elements.events.textContent, '9');
assert.equal(elements.modeBadge.textContent, '自动');

const hudWrites = {
  timeLabel: writeSnapshot(elements.timeLabel),
  hudTime: writeSnapshot(elements.hudTime),
  hudSub: writeSnapshot(elements.hudSub),
  hudNotes: writeSnapshot(elements.hudNotes),
  hash: writeSnapshot(elements.hash),
  events: writeSnapshot(elements.events),
  modeBadge: writeSnapshot(elements.modeBadge),
};
view.updateHud({
  hud,
  loaded: {},
  playing: true,
  time: 0.75,
  end: 1,
  density: null,
  ab: { a: 0.1, b: 0.9 },
});
for (const [name, expected] of Object.entries(hudWrites)) {
  assert.deepEqual(writeSnapshot(elements[name]), expected, `${name} is unchanged on repeat`);
}

view.updateMode({ mode: 'auto', loaded: true });
assert.equal(elements.showOpponent.disabled, false);
assert.equal(elements.runToEnd.disabled, false);
assert.equal(elements.modeBadge.classList.contains('accent'), true);
const modeWrites = {
  showOpponent: writeSnapshot(elements.showOpponent),
  runToEnd: writeSnapshot(elements.runToEnd),
  modeBadge: writeSnapshot(elements.modeBadge),
  modeHint: writeSnapshot(elements.modeHint),
};
view.updateMode({ mode: 'auto', loaded: true });
for (const [name, expected] of Object.entries(modeWrites)) {
  assert.deepEqual(writeSnapshot(elements[name]), expected, `${name} is unchanged on repeat`);
}
view.updateMode({ mode: 'preview', loaded: true });
assert.equal(elements.showOpponent.disabled, true);
assert.equal(elements.runToEnd.disabled, true);
assert.equal(elements.modeBadge.textContent, '预览');
assert.equal(elements.modeBadge.classList.contains('accent'), false);
assert.equal(elements.modeBadge.writes.classToggles.get('accent'), 2);

const trackMeta = {
  title: 'Synthetic Preview',
  artist: 'Fixture',
  id: 'synthetic',
  path: 'synthetic.json',
  diff: 'h',
  level: 12,
};
view.updateTrackLabel({ trackMeta, loaded: null });
assert.equal(elements.trackTitle.textContent, 'Synthetic Preview · HARD 12');
assert.equal(elements.trackSub.textContent, 'Fixture · synthetic · synthetic.json');
assert.equal(elements.hudTrack.textContent, 'Synthetic Preview · HARD 12');
const trackWrites = {
  trackTitle: writeSnapshot(elements.trackTitle),
  trackSub: writeSnapshot(elements.trackSub),
  hudTrack: writeSnapshot(elements.hudTrack),
};
view.updateTrackLabel({ trackMeta, loaded: null });
for (const [name, expected] of Object.entries(trackWrites)) {
  assert.deepEqual(writeSnapshot(elements[name]), expected, `${name} is unchanged on repeat`);
}

view.updateFps(59.6);
assert.equal(elements.hudFps.textContent, '60 fps');
assert.equal(elements.hudFps.writes.text, 1);
view.updateFps(59.6);
assert.equal(elements.hudFps.writes.text, 1);
view.updateFps(61.4);
assert.equal(elements.hudFps.textContent, '61 fps');
assert.equal(elements.hudFps.writes.text, 2);

view.setStatus('working');
assert.equal(elements.status.textContent, 'working');
assert.equal(elements.status.writes.text, 1);
view.setStatus('working');
assert.equal(elements.status.writes.text, 1, 'repeated status text is not rewritten');
assert.equal(statusTimer, 2, 'repeated status still refreshes its timeout');
view.setStatus('');
assert.equal(elements.status.classList.contains('hidden'), true);

console.log('viewer playback view tests passed');
