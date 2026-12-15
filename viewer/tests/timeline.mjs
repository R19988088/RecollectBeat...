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
  const fills = [];
  const ctx = {
    save() {}, restore() {}, beginPath() {}, clip() {}, fillText() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {},
    rect() {},
    fillRect(left, top, width) { fills.push([left, left + width]); },
  };
  const snapshot = { first: 0, end: 10, time: 5, ab: {}, density: { counts: Array(500).fill(1) } };
  const view = new TimelineView({
    canvas: { width: 1000, height: 40, getContext: () => ctx },
    getSnapshot: () => snapshot, windowRef: { devicePixelRatio: 2 },
  });
  view.draw();
  assert.deepEqual(fills[0], [0, 1000]);
  for (const time of [5.01, 5]) {
    fills.length = 0;
    snapshot.time = time;
    view.draw();
    const [left, right] = fills[0];
    assert.ok(left <= 492 && right >= 509 && right - left < 30);
  }
  fills.length = 0;
  snapshot.ab.a = 4;
  view.draw();
  assert.deepEqual(fills[0], [0, 1000]);
  fills.length = 0;
  snapshot.hoverTime = 2;
  view.draw();
  assert.deepEqual(fills[0], [0, 1000]);
}

function redrawThreshold() {
  const fills = [];
  const ctx = {
    save() {}, restore() {}, beginPath() {}, clip() {}, fillText() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {},
    rect() {},
    fillRect(left, top, width) { fills.push([left, left + width]); },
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

  const redraw = () => {
    fills.length = 0;
    view.draw();
    return fills.length ? fills[0] : null;
  };

  assert.deepEqual(redraw(), [0, 1000]);

  for (const time of [5.001, 5.003, 5.004]) {
    snapshot.time = time;
    assert.equal(redraw(), null, 'sub-pixel playhead movement must not repaint');
  }

  snapshot.time = 5.006;
  let range = redraw();
  assert.ok(range, 'accumulated playhead movement must repaint');
  assert.ok(range[1] - range[0] < 30, 'threshold repaint should stay partial');

  snapshot.time = 5.0065;
  view.invalidate();
  range = redraw();
  assert.ok(range, 'invalidate must repaint without playhead movement');
  assert.ok(range[1] - range[0] < 30, 'forced repaint should keep dirty-region clipping');

  snapshot.ab.a = 4;
  assert.deepEqual(redraw(), [0, 1000]);

  snapshot.hoverTime = 2;
  assert.deepEqual(redraw(), [0, 1000]);

  snapshot.density = { counts: Array(100).fill(2), max: 2 };
  assert.deepEqual(redraw(), [0, 1000]);
}

function pixelRatioChangeInvalidates() {
  const fills = [];
  const ctx = {
    save() {}, restore() {}, beginPath() {}, clip() {}, fillText() {},
    moveTo() {}, lineTo() {}, closePath() {}, fill() {},
    rect() {},
    fillRect(left, top, width) { fills.push([left, left + width]); },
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
  fills.length = 0;
  view.draw();
  assert.equal(fills.length > 0, true);

  wrap.clientWidth = 450;
  wrap.clientHeight = 15;
  windowRef.devicePixelRatio = 2;
  view.resize();
  assert.deepEqual([canvas.width, canvas.height], [900, 30]);
  assert.equal(resizeCalls, 2);
  fills.length = 0;
  view.draw();
  assert.equal(fills.length > 0, true, 'pixel-ratio change must repaint even at the same backing size');
}

function cachedLayers() {
  function layerContext(sink) {
    return {
      fillStyle: '',
      fillRect(left, top, width, height) {
        sink.push({ style: this.fillStyle, left, top, width, height });
      },
    };
  }

  let created = 0;
  const createdLayers = [];
  const createLayer = (width, height) => {
    created += 1;
    const sink = [];
    const canvas = {
      width,
      height,
      sink,
      getContext() {
        return layerContext(sink);
      },
    };
    createdLayers.push(canvas);
    return canvas;
  };

  const clips = [];
  const blits = [];
  const fills = [];
  let layerClip = null;
  const ctx = {
    fillStyle: '',
    font: '',
    save() {},
    restore() {},
    beginPath() {},
    clip() {},
    fillRect(left, top, width, height) {
      fills.push({ style: this.fillStyle, left, top, width, height });
    },
    fillText() {},
    moveTo() {},
    lineTo() {},
    closePath() {},
    fill() {},
    rect(left, top, width) {
      clips.push([left, left + width]);
      layerClip = [left, left + width];
    },
    drawImage(
      image,
      sourceX,
      sourceY,
      sourceWidth,
      sourceHeight,
      destinationX,
      destinationY,
      destinationWidth,
      destinationHeight,
    ) {
      blits.push({
        image,
        clip: layerClip,
        sourceX,
        sourceY,
        sourceWidth,
        sourceHeight,
        destinationX,
        destinationY,
        destinationWidth,
        destinationHeight,
      });
    },
  };
  const canvas = { width: 1000, height: 60, getContext: () => ctx };
  const snapshot = {
    first: 0,
    end: 10,
    time: 5,
    ab: { a: 1, b: 8 },
    density: { counts: Array(100).fill(1), max: 1 },
  };
  const view = new TimelineView({
    canvas,
    getSnapshot: () => snapshot,
    windowRef: { devicePixelRatio: 2 },
    createLayer,
  });

  view.draw();
  assert.equal(created, 2, 'first paint builds dark and gold density layers');
  assert.deepEqual(createdLayers[0].sink.slice(0, 2).map(entry => entry.style), [
    '#14100a',
    'rgba(240, 200, 90, 0.12)',
  ]);
  assert.equal(createdLayers[0].sink[2].style, '#4a3a1c');
  assert.deepEqual(createdLayers[1].sink.slice(0, 2).map(entry => entry.style), [
    '#14100a',
    'rgba(240, 200, 90, 0.12)',
  ]);
  assert.equal(createdLayers[1].sink[2].style, '#f0c55e');
  assert.equal(blits.length, 2, 'first paint blits the dark layer then the gold prefix');
  assert.equal(blits[0].image, createdLayers[0]);
  assert.equal(blits[1].image, createdLayers[1]);
  assert.deepEqual(
    blits.slice(0, 2).map(entry => [entry.destinationX, entry.destinationWidth]),
    [[0, 1000], [0, 500]],
    'first paint blits the whole dark layer and only the played gold prefix',
  );
  assert.equal(clips.length, 0, 'a full repaint skips clip state');

  snapshot.time = 5.2;
  view.draw();
  assert.equal(created, 2, 'playhead movement reuses cached layers');
  assert.ok(blits.at(-1).destinationWidth < 80, 'cached repaint stays bounded to the playhead');
  assert.ok(blits.at(-2).destinationWidth < 80, 'dark layer blit stays bounded to the playhead');
  assert.equal(blits.length, 4);
  assert.equal(clips.length, 0, 'a partial repaint without in-region markers skips clip state');

  snapshot.hoverTime = 2;
  view.draw();
  assert.equal(created, 2, 'hover repaint reuses cached layers');
  assert.deepEqual(
    blits.slice(-2).map(entry => [entry.destinationX, entry.destinationWidth]),
    [[0, 1000], [0, 520]],
    'a hover change repaints the whole timeline',
  );
  assert.equal(blits.length, 6);
  assert.equal(clips.length, 0);

  snapshot.ab.a = 2;
  view.draw();
  assert.equal(created, 4, 'A-B marker changes rebuild the layers with the shaded loop region');
  assert.equal(blits.length, 8);

  snapshot.hoverTime = 5.2;
  view.draw();
  snapshot.time = 5.21;
  view.draw();
  assert.equal(created, 4, 'a moving hover marker still reuses cached layers');
  assert.equal(clips.length, 0, 'an in-region hover line stays inside the dirty region');
  assert.equal(blits.length, 12);

  snapshot.ab = { a: 5.1, b: 5.3 };
  view.draw();
  snapshot.time = 5.22;
  view.draw();
  assert.equal(created, 6, 'moving A-B markers still reuse cached layers');
  assert.equal(blits.length, 16);
  assert.equal(clips.length, 1, 'labels that extend into the dirty region redraw clipped');
}

redrawBounds();
redrawThreshold();
pixelRatioChangeInvalidates();
cachedLayers();
density();
mapping();
frames();
console.log('timeline tests passed');
