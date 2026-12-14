import assert from 'node:assert/strict';
import { TimelineView } from '../www/timeline-view.mjs';
import { binAtTime, densityFromChart, frameAtTime, timeAtX, xAtTime } from '../www/timeline.mjs';

function density() {
  const result = densityFromChart(
    {
      notes: [
        { starttime: 0, flytime: 0 },
        { starttime: 500, flytime: 250 },
        { starttime: 1000, flytime: 0 },
        { starttime: 2000, flytime: 0 },
      ],
    },
    -0.1,
    2,
    4,
  );
  assert.deepEqual(result, {
    bins: 4,
    first_time: -0.1,
    end_time: 2,
    counts: [1, 1, 1, 0],
  });
}

function mapping() {
  const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 1e-12);
  assert.equal(timeAtX(0, 100, -0.1, 2), -0.1);
  near(timeAtX(50, 100, -0.1, 2), 0.95);
  assert.equal(timeAtX(-1, 0, -0.1, 2), -0.1);
  assert.equal(timeAtX(101, 100, -0.1, 2), 2);
  assert.equal(xAtTime(-0.1, 100, -0.1, 2), 0);
  near(xAtTime(0.95, 100, -0.1, 2), 50);
  assert.equal(xAtTime(2, 100, -0.1, 2), 100);
  assert.equal(binAtTime(-0.1, -0.1, 2, 4), 0);
  assert.equal(binAtTime(2, -0.1, 2, 4), 4);
}

function frames() {
  assert.equal(frameAtTime(0), 0);
  assert.equal(frameAtTime(1 / 60), 1);
  assert.equal(frameAtTime(2.5), 150);
}

function redrawBounds() {
  const clips = [];
  const ctx = {
    save() {}, restore() {}, beginPath() {}, clip() {}, fillRect() {}, fillText() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {},
    rect(left, top, width) { clips.push([left, left + width]); },
  };
  const snapshot = { first: 0, end: 10, time: 5, ab: {}, density: { counts: Array(500).fill(1) } };
  const view = new TimelineView({
    canvas: { width: 1000, height: 40, getContext: () => ctx },
    getSnapshot: () => snapshot, windowRef: { devicePixelRatio: 2 },
  });
  view.draw();
  assert.deepEqual(clips.at(-1), [0, 1000]);
  for (const time of [5.01, 5]) {
    snapshot.time = time;
    view.draw();
    const [left, right] = clips.at(-1);
    assert.ok(left <= 492 && right >= 509 && right - left < 30);
  }
  snapshot.ab.a = 4;
  view.draw();
  assert.deepEqual(clips.at(-1), [0, 1000]);
  snapshot.hoverTime = 2;
  view.draw();
  assert.deepEqual(clips.at(-1), [0, 1000]);
}

function redrawThreshold() {
  const clips = [];
  const ctx = {
    save() {}, restore() {}, beginPath() {}, clip() {}, fillRect() {}, fillText() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {},
    rect(left, top, width) { clips.push([left, left + width]); },
  };
  const snapshot = {
    first: 0,
    end: 10,
    time: 5,
    ab: {},
    density: { counts: Array(100).fill(1), max: 1 },
  };
  const view = new TimelineView({
    canvas: { width: 1000, height: 40, getContext: () => ctx },
    getSnapshot: () => snapshot,
    windowRef: { devicePixelRatio: 2 },
  });

  view.draw();
  assert.equal(clips.length, 1);

  for (const time of [5.001, 5.003, 5.004]) {
    snapshot.time = time;
    view.draw();
  }
  assert.equal(clips.length, 1, 'sub-pixel playhead movement must not repaint');

  snapshot.time = 5.006;
  view.draw();
  assert.equal(clips.length, 2, 'accumulated playhead movement must repaint');
  assert.ok(clips.at(-1)[1] - clips.at(-1)[0] < 30, 'threshold repaint should stay partial');

  snapshot.time = 5.0065;
  view.invalidate();
  view.draw();
  assert.equal(clips.length, 3, 'invalidate must repaint without playhead movement');
  assert.ok(clips.at(-1)[1] - clips.at(-1)[0] < 30, 'forced repaint should keep dirty-region clipping');

  snapshot.ab.a = 4;
  view.draw();
  assert.deepEqual(clips.at(-1), [0, 1000]);

  snapshot.hoverTime = 2;
  view.draw();
  assert.deepEqual(clips.at(-1), [0, 1000]);

  snapshot.density = { counts: Array(100).fill(2), max: 2 };
  view.draw();
  assert.deepEqual(clips.at(-1), [0, 1000]);
}

function pixelRatioChangeInvalidates() {
  const clips = [];
  const ctx = {
    save() {}, restore() {}, beginPath() {}, clip() {}, fillRect() {}, fillText() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {},
    rect(left, top, width) { clips.push([left, left + width]); },
  };
  const canvas = { width: 900, height: 30, getContext: () => ctx };
  const wrap = { clientWidth: 600, clientHeight: 20 };
  const windowRef = { devicePixelRatio: 1.5 };
  const snapshot = {
    first: 0,
    end: 10,
    time: 5,
    ab: {},
    density: { counts: Array(100).fill(1), max: 1 },
  };
  let resizeCalls = 0;
  const view = new TimelineView({
    canvas,
    wrap,
    getSnapshot: () => snapshot,
    onResize: () => { resizeCalls += 1; },
    windowRef,
  });
  view.resize();
  view.draw();
  assert.equal(clips.length, 1);

  wrap.clientWidth = 450;
  wrap.clientHeight = 15;
  windowRef.devicePixelRatio = 2;
  view.resize();
  assert.deepEqual([canvas.width, canvas.height], [900, 30]);
  assert.equal(resizeCalls, 2);
  view.draw();
  assert.equal(clips.length, 2, 'pixel-ratio change must repaint even at the same backing size');
}

redrawBounds();
redrawThreshold();
pixelRatioChangeInvalidates();
density();
mapping();
frames();
console.log('timeline tests passed');
