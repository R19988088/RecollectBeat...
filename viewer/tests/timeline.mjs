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

redrawBounds();
density();
mapping();
frames();
console.log('timeline tests passed');
