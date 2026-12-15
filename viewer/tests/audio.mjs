import assert from 'node:assert/strict';
import { AudioEngine } from '../www/audio.mjs';
import {
  EVENT_KIND,
  PACKED_EVENTS_HEADER,
  PACKED_EVENT_STRIDE,
} from '../www/viewer.mjs';

function packedSfx(rows, total = rows.length) {
  const packed = new Float64Array(PACKED_EVENTS_HEADER + rows.length * PACKED_EVENT_STRIDE);
  packed[0] = total;
  packed[1] = rows.length;
  rows.forEach((row, index) => {
    const values = row.length >= PACKED_EVENT_STRIDE ? row : [...row, 1];
    packed.set(values, PACKED_EVENTS_HEADER + index * PACKED_EVENT_STRIDE);
  });
  return packed;
}

class FakeGain {
  constructor() {
    this.gain = { value: 0 };
    this.connections = [];
  }

  connect(node) {
    this.connections.push(node);
    return node;
  }
}

class FakeSource {
  constructor(context) {
    this.context = context;
    this.buffer = null;
    this.playbackRate = { value: 1 };
    this.connections = [];
    this.startCalls = [];
    this.stopCalls = 0;
    this.onended = null;
  }

  connect(node) {
    this.connections.push(node);
    return node;
  }

  start(...args) {
    this.startCalls.push(args);
  }

  stop() {
    this.stopCalls += 1;
  }

  disconnect() {}
}

class FakeContext {
  constructor(options) {
    this.options = options;
    this.state = 'running';
    this.currentTime = 10;
    this.destination = { type: 'destination' };
    this.sources = [];
    this.gains = [];
  }

  createGain() {
    const gain = new FakeGain();
    this.gains.push(gain);
    return gain;
  }

  createBufferSource() {
    const source = new FakeSource(this);
    this.sources.push(source);
    return source;
  }

  decodeAudioData(data) {
    return Promise.resolve({ duration: data.duration ?? data.byteLength ?? 3, data });
  }

  resume() {
    this.state = 'running';
    return Promise.resolve();
  }
}

function file(name, duration = 3) {
  return {
    name,
    arrayBuffer: async () => ({ duration, byteLength: duration }),
  };
}

function resources() {
  const reads = [];
  return {
    reads,
    async audioData(song) {
      reads.push(['audio', song.id]);
      return { url: `/audio/${song.id}.ogg`, data: { duration: 4, byteLength: 4 } };
    },
    async sfxData(name) {
      reads.push(['sfx', name]);
      return { duration: 0.1, byteLength: 1 };
    },
  };
}

async function playbackLifecycle() {
  const sourceResources = resources();
  const engine = new AudioEngine(sourceResources, () => FakeContext);
  const errors = [];
  await engine.loadFile(file('preview.ogg'), {
    time: 1,
    speed: 1.5,
    playing: false,
    onReadError: (error) => errors.push(['read', error]),
    onDecodeError: (label, error) => errors.push(['decode', label, error]),
  });
  assert.equal(errors.length, 0);
  assert.deepEqual(engine.context.options, { latencyHint: 'interactive' });
  assert.deepEqual(engine.snapshot(true, false), {
    kind: 'file',
    src: null,
    ok: true,
    pending: false,
    playing: false,
    duration: 3,
    startOffset: 1,
    context: 'running',
    contextTime: 10,
    sfxSet: 'default1',
    sfxLoaded: 0,
    sfxPlayed: 0,
    useSongAudio: true,
    useSfx: false,
  });

  engine.setOffset(0.25);
  engine.startAt(1, 2);
  assert.equal(engine.isPlaying(), true);
  assert.deepEqual(engine.context.sources[0].startCalls, [[10, 0.75]]);
  engine.context.currentTime = 10.5;
  assert.equal(engine.clockTime(0, 2), 2);

  engine.stopSource();
  assert.equal(engine.isPlaying(), false);
  engine.seek(2, false, 1);
  assert.equal(engine.snapshot(false, false).startOffset, 1.75);
  engine.startAt(-1, 1);
  assert.equal(engine.isPending(), true);
  const scheduled = engine.context.sources.at(-1);
  assert.deepEqual(scheduled.startCalls, [[11.75, 0]]);
  assert.equal(engine.clockTime(0, 1), -1);
  engine.context.currentTime = 11.8;
  assert.equal(engine.isPending(), false);
  assert.ok(Math.abs(engine.clockTime(0, 1) - 0.3) < 1e-9);
  engine.startAt(0.5, 1);
  assert.equal(scheduled.stopCalls, 1);
  assert.equal(engine.isPending(), false);
  assert.equal(engine.context.sources.at(-1).startCalls[0][1], 0.25);
  engine.context.currentTime = 12;
  engine.setOffset(-0.25);
  engine.seek(-1.25, true, 2);
  const fast = engine.context.sources.at(-1);
  assert.deepEqual(fast.startCalls, [[12.5, 0]]);
  assert.equal(engine.clockTime(0, 2), -1.25);
  engine.seek(-0.5, false, 1);
  assert.equal(fast.stopCalls, 1);
  assert.equal(engine.isPending(), false);
  engine.startAt(4, 1);
  assert.equal(engine.isPlaying(), false);
  await engine.loadFile(file('late.ogg', 3), {
    getPlayback: () => ({ time: -0.75, speed: 0.5, playing: true }),
  });
  assert.deepEqual(engine.context.sources.at(-1).startCalls, [[13, 0]]);
  engine.clear();
  assert.equal(engine.isPending(), false);
}

async function songAndStaleFileRequests() {
  const deferred = [];
  const engine = new AudioEngine(
    {
      audioData: async () => ({ url: '/song.ogg', data: { duration: 4, byteLength: 4 } }),
      sfxData: async () => ({ duration: 0.1, byteLength: 1 }),
    },
    () => FakeContext,
  );
  const first = {
    name: 'first.ogg',
    arrayBuffer: () => new Promise((resolve) => deferred.push(resolve)),
  };
  const second = file('second.ogg', 5);
  const firstLoad = engine.loadFile(first, {
    time: 0,
    speed: 1,
    playing: false,
    onReadError() {},
    onDecodeError() {},
  });
  await engine.loadFile(second, {
    time: 0,
    speed: 1,
    playing: false,
    onReadError() {},
    onDecodeError() {},
  });
  deferred[0]({ duration: 2, byteLength: 2 });
  await firstLoad;
  assert.equal(engine.snapshot(false, false).duration, 5);
  await engine.loadSong({ id: 'song-1' }, {
    time: 0,
    speed: 1,
    playing: false,
    onReadError() {},
    onDecodeError() {},
  });
  assert.equal(engine.snapshot(false, false).kind, 'song');
  assert.equal(engine.snapshot(false, false).src, '/song.ogg');
}

async function sfxLifecycle() {
  const sourceResources = resources();
  const engine = new AudioEngine(sourceResources, () => FakeContext);
  await engine.loadSfxSet('arcade', {
    just: 'just.ogg',
    great: 'great.ogg',
    rival: 'rival.ogg',
  });
  assert.equal(engine.sfxSetName(), 'arcade');
  assert.equal(engine.sfxCount(), 3);
  assert.deepEqual(sourceResources.reads, [
    ['sfx', 'just.ogg'],
    ['sfx', 'great.ogg'],
    ['sfx', 'rival.ogg'],
  ]);
  engine.playEvent([0, 0, 0, 'hit', 0], true);
  engine.playEvent([0, 1, 0, 'hit', 1], true);
  engine.playEvent([0, 0, 0, 'point-keep', 0], true);
  engine.playEvent([0, 0, 0, 'hit', 0], false);
  assert.equal(engine.sfxPlayedCount(), 3);
  const [local, rival, point] = engine.context.sources.slice(-3);
  assert.equal(local.connections[0], point.connections[0]);
  assert.equal(local.connections[0].gain.value, 0.75);
  assert.equal(rival.connections[0].gain.value, 0.45);
  assert.deepEqual(local.connections[0].connections, [engine.masterGain]);
  assert.equal(engine.snapshot(false, true).sfxPlayed, 3);

  engine.clearSfx();
  assert.equal(engine.sfxCount(), 0);
}

async function batchSfx() {
  const engine = new AudioEngine(resources(), () => FakeContext);
  await engine.loadSfxSet('arcade', {
    just: 'just.ogg',
    great: 'great.ogg',
    rival: 'rival.ogg',
  });

  let sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [10, 0, 0, EVENT_KIND.hit, 0, 0, 0],
    [10, 0, 1, EVENT_KIND.hit, 0, 0, 0],
  ]), true), 2);
  assert.equal(engine.context.sources.length - sources, 1, 'same frame/player/key is one source');
  assert.equal(engine.sfxPlayedCount(), 1);
  assert.deepEqual(engine.context.sources.at(-1).startCalls, [[]], 'batch sources start immediately');

  sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [20, 0, 2, EVENT_KIND.hit, 0, 0, 0],
    [21, 0, 3, EVENT_KIND.hit, 0, 0, 0],
  ]), true), 2);
  assert.equal(engine.context.sources.length - sources, 2, 'different frames stay separate');

  sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [30, 0, 4, EVENT_KIND.hit, 0, 0, 0],
    [30, 1, 5, EVENT_KIND.hit, 0, 0, 0],
    [30, 0, 6, EVENT_KIND.hit, 1, 0, 0],
  ]), true), 3);
  assert.equal(
    engine.context.sources.length - sources,
    3,
    'different players or sound keys stay separate',
  );

  sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [31, 0, 5, EVENT_KIND.hit, 0, 0, 0],
    [31, 0, 6, EVENT_KIND.pointKeep, 0, 0, 0],
  ]), true), 2);
  assert.equal(
    engine.context.sources.length - sources,
    1,
    'a local hit and point keep share one voice',
  );

  sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [32, 1, 6, EVENT_KIND.hit, 0, 0, 0],
    [32, 1, 7, EVENT_KIND.pointKeep, 0, 0, 0],
  ]), true), 2);
  assert.equal(
    engine.context.sources.length - sources,
    2,
    'rival hit and point keep voices stay distinct',
  );

  sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [35, 0, 6, EVENT_KIND.hit, 0, 0, 0, 0],
    [35, 1, 7, EVENT_KIND.hit, 0, 0, 0, 0],
  ]), true), 2);
  assert.equal(
    engine.context.sources.length,
    sources,
    'Rust-flagged inaudible events create no source',
  );

  sources = engine.context.sources.length;
  const played = engine.sfxPlayedCount();
  assert.equal(engine.playEvents(packedSfx([
    [40, 0, 7, EVENT_KIND.hit, 0, 0, 0],
    [40, 0, 8, EVENT_KIND.hit, 0, 0, 0],
  ], 17), false), 17);
  assert.equal(engine.context.sources.length, sources, 'disabled SFX creates no sources');
  assert.equal(engine.sfxPlayedCount(), played, 'disabled SFX does not count a playback');
}

async function scheduledSfx() {
  const engine = new AudioEngine(resources(), () => FakeContext);
  await engine.loadSfxSet('arcade', {
    just: 'just.ogg',
    great: 'great.ogg',
    rival: 'rival.ogg',
  });

  // Frame 0 = 0s, 30 = 0.5s, 60 = 1s. AutoPlay pre-schedules both halves.
  engine.setSfxSchedule(Float64Array.from([
    3,
    0, 0, 0, 1,
    30, 1, 0, 1,
    60, 0, 0, 1,
  ]), 'auto');
  assert.equal(engine.automaticSfxOnly(), true);
  engine.context.currentTime = 10;

  let sources = engine.context.sources.length;
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length - sources, 1, 'only the lookahead window is queued');
  assert.deepEqual(engine.context.sources.at(-1).startCalls, [[]], 'a due event starts now');

  engine.pumpSfxSchedule(0.4, 1, true);
  assert.equal(engine.context.sources.length - sources, 2);
  assert.deepEqual(engine.context.sources.at(-1).startCalls, [[10.1]], 'future event uses start(when)');
  assert.equal(engine.scheduledSources.size, 1);

  sources = engine.context.sources.length;
  assert.equal(engine.playEvents(packedSfx([
    [70, 0, 0, EVENT_KIND.hit, 0, 0, 0],
    [70, 1, 1, EVENT_KIND.hit, 0, 0, 0],
  ]), true), 2);
  assert.equal(engine.context.sources.length, sources, 'AutoPlay logs yield to the pre-schedule');

  engine.setSfxSchedule(null);
  engine.setSfxSchedule(Float64Array.from([1, 600, 1, 0, 1]), 'game');
  sources = engine.context.sources.length;
  engine.playEvents(packedSfx([
    [80, 0, 2, EVENT_KIND.hit, 0, 0, 0, 1],
    [80, 1, 3, EVENT_KIND.hit, 0, 0, 0, 0],
  ]), true);
  assert.equal(
    engine.context.sources.length - sources,
    1,
    'manual local touch plays while a Rust-silenced scheduled rival source stays quiet',
  );
  assert.equal(engine.context.sources.at(-1).connections[0].gain.value, 0.75);

  sources = engine.context.sources.length;
  engine.playEvents(packedSfx([
    [85, 1, 4, EVENT_KIND.hit, 0, 0, 0, 1],
  ]), true);
  assert.equal(
    engine.context.sources.length - sources,
    1,
    'manual rival reflections flagged audible by Rust play immediately',
  );
  assert.equal(engine.context.sources.at(-1).connections[0].gain.value, 0.45);
  assert.equal(
    engine.context.sources.at(-1).buffer,
    engine.sfxBuffers.get('rival'),
    'a rival reflection hit uses the rival voice',
  );

  sources = engine.context.sources.length;
  engine.playEvent([86, 1, 5, 'hit', 0, 0, 0, 0], true);
  engine.playEvent([86, 1, 6, 'hit', 0, 0, 0, 1], true);
  assert.equal(
    engine.context.sources.length - sources,
    1,
    'the single-event path honors the Rust sfx flag in manual play',
  );
  assert.equal(engine.context.sources.at(-1).connections[0].gain.value, 0.45);

  sources = engine.context.sources.length;
  engine.pumpSfxSchedule(0.5, 1, false);
  assert.equal(engine.context.sources.length, sources, 'paused transport queues nothing');

  engine.resetSfxSchedule(5, true, 1);
  assert.equal(engine.scheduledSources.size, 0, 'seek cancels queued sources');
  assert.equal(engine.context.sources.length, sources, 'seek does not replay past events');

  engine.setSfxSchedule(Float64Array.from([1, 6, 0, 0, 1]), 'auto');
  engine.context.state = 'suspended';
  engine.resetSfxSchedule(0, false, 1);
  sources = engine.context.sources.length;
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length, sources, 'a suspended clock queues nothing');
  engine.context.state = 'running';
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length - sources, 1, 'the event survives until audio runs');

  engine.setSfxEnabled(false);
  engine.setSfxSchedule(Float64Array.from([1, 6, 0, 0, 1]), 'auto');
  engine.resetSfxSchedule(0, false, 1);
  sources = engine.context.sources.length;
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length, sources, 'disabled SFX queues nothing');
  engine.setSfxEnabled(true);
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length - sources, 1);

  const burst = [40];
  for (let index = 0; index < 40; index += 1) {
    burst.push(0, index % 2, (index % 2) * 3, 1);
  }
  engine.setSfxSchedule(Float64Array.from(burst), 'auto');
  engine.resetSfxSchedule(0, false, 1);
  sources = engine.context.sources.length;
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length - sources, 40, 'one frame queues the full burst');
  engine.pumpSfxSchedule(0, 1, true);
  assert.equal(engine.context.sources.length - sources, 40, 'the burst is not queued twice');
  engine.setSfxSchedule(Float64Array.from([1, 30, 0, 0, 1]), 'auto');
  engine.resetSfxSchedule(0, false, 1);
  sources = engine.context.sources.length;
  engine.pumpSfxSchedule(0.75, 1, true);
  assert.equal(
    engine.context.sources.length - sources,
    1,
    'a late frame still starts an overdue event instead of dropping it',
  );

  engine.setSfxSchedule(Float64Array.from([1, 30, 0, 0, 1]), 'auto');
  engine.resetSfxSchedule(0, false, 1);
  engine.pumpSfxSchedule(0, 2, true);
  assert.deepEqual(engine.context.sources.at(-1).startCalls, [[10.25]], 'speed scales the deadline');

  assert.throws(
    () => engine.setSfxSchedule(Float64Array.from([2, 0, 0, 0, 1]), 'auto'),
    /invalid SFX schedule/,
  );
  assert.equal(engine.hasSfxSchedule(), false);
  assert.equal(engine.automaticSfxOnly(), false);
}

await playbackLifecycle();
await songAndStaleFileRequests();
await sfxLifecycle();
await batchSfx();
await scheduledSfx();
console.log('audio engine tests passed');
