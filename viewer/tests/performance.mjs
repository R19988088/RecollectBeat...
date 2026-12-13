#!/usr/bin/env node
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { Cdp, ROOT, requireBuild, sleep, startChrome, startServer } from './browser-driver.mjs';

const CHARTS = path.resolve(
  process.env.RB_BENCH_CHARTS || path.join(ROOT, 'tests', 'fixtures'),
);
const CHART = process.env.RB_BENCH_CHART || 'synthetic.json';
const START_TIME = Number.parseFloat(process.env.RB_BENCH_START || '0');
const CALLS = Number.parseInt(process.env.RB_BENCH_CALLS || '600', 10);
const MODE = process.env.RB_BENCH_MODE || 'preview';
const RAF = Number(process.env.RB_BENCH_RAF || 0);
const DENSE = process.env.RB_BENCH_DENSE === '1';
const UNPACED = process.env.RB_UNPACED_RAF === '1';
const DENSE_COPY_SPACING_MS = 5;

function denseChart() {
  const source = JSON.parse(fs.readFileSync(path.join(ROOT, 'tests/fixtures/synthetic.json'), 'utf8'));
  const notes = [];
  const sopoints = [];
  for (let copy = 0; copy < 100; copy += 1) {
    const offset = notes.length;
    const shift = copy * DENSE_COPY_SPACING_MS;
    for (const note of source.notes) {
      notes.push({ ...note, id: offset + note.id, starttime: shift + note.starttime,
        source: note.source < 0 ? note.source : note.source + offset,
        reflectnotes: note.reflectnotes.map(index => offset + index) });
    }
    for (const point of source.sopoints) {
      sopoints.push({ ...point, noteid: offset + point.noteid, starttime: shift + point.starttime });
    }
  }
  return JSON.stringify({
    ...source,
    notes,
    sopoints,
    length: source.length + 99 * DENSE_COPY_SPACING_MS,
    numnotes: notes.length,
    numsopoints: sopoints.length,
    numgeneratednotes: source.numgeneratednotes * 100,
  });
}

function checkBenchmarkInputs() {
  if (!['preview', 'auto', 'game'].includes(MODE)) throw new Error('invalid RB_BENCH_MODE');
  if (!Number.isSafeInteger(RAF) || RAF < 0) throw new Error('invalid RB_BENCH_RAF');
  if (!Number.isInteger(CALLS) || CALLS < 1) throw new Error('RB_BENCH_CALLS must be a positive integer');
  if (!Number.isFinite(START_TIME)) throw new Error('RB_BENCH_START must be finite');
  if (!fs.existsSync(CHARTS)) throw new Error(`chart directory not found: ${CHARTS}`);
}

async function evaluate(cdp, sessionId, expression) {
  const result = await cdp.send(
    'Runtime.evaluate',
    { expression, returnByValue: true, awaitPromise: true },
    sessionId,
  );
  if (result.exceptionDetails) {
    throw new Error(result.exceptionDetails.exception?.description || result.exceptionDetails.text);
  }
  return result.result?.value;
}

async function waitFor(cdp, sessionId, expression) {
  const deadline = Date.now() + 20000;
  while (Date.now() < deadline) {
    if (await evaluate(cdp, sessionId, expression)) return;
    await sleep(50);
  }
  throw new Error(`timeout waiting for ${expression}`);
}

async function main() {
  requireBuild();
  checkBenchmarkInputs();
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'rbviewer-perf-'));
  const library = process.env.RB_LIBRARY_DIR || process.env.RB_DATA_DIR;
  const { child: server, port } = await startServer(
    CHARTS, process.env.RB_SKIN_DIR, library ? path.resolve(library) : path.join(profile, 'empty-library'),
  );
  const { child: chrome, wsUrl } = await startChrome(profile, 'gl');
  const cdp = new Cdp(wsUrl);

  try {
    await cdp.open();
    const url = `http://127.0.0.1:${port}/?chart=${encodeURIComponent(CHART)}&opponent=1&mode=${MODE}`;
    const { targetId } = await cdp.send('Target.createTarget', { url });
    const { sessionId } = await cdp.send('Target.attachToTarget', { targetId, flatten: true });
    await cdp.send('Runtime.enable', {}, sessionId);
    await waitFor(
      cdp,
      sessionId,
      'Boolean(window.__rbViewer?.ready && window.__rbViewer.loaded()?.loaded)',
    );

    if (DENSE) {
      await evaluate(cdp, sessionId, `window.__rbViewer.loadChartText(${JSON.stringify(denseChart())}, 'dense.json')`);
    }
    const result = await evaluate(
      cdp,
      sessionId,
      `(async () => {
        const viewer = window.__rbViewer;
        const stats = samples => {
          samples.sort((left, right) => left - right);
          const percentile = fraction => samples[Math.ceil(samples.length * fraction) - 1];
          return { samples: samples.length, p50_ms: percentile(.5), p95_ms: percentile(.95),
            p99_ms: percentile(.99), max_ms: samples.at(-1),
            over_1920_fps_budget: samples.filter(ms => ms > 1000 / 1920).length,
            over_240_fps_budget: samples.filter(ms => ms > 1000 / 240).length,
            over_25_ms: samples.filter(ms => ms > 25).length };
        };
        const intervals = [];
        const slowRaf = [];
        let rafDiagnostics = null;
        if (${RAF}) {
          const next = () => new Promise(resolve => requestAnimationFrame(resolve));
          viewer.setTime(${START_TIME});
          viewer.play();
          for (let warmup = 0; warmup < 60 && viewer.transport().playing; warmup += 1) await next();
          viewer.pause();
          viewer.setTime(${START_TIME});
          await next();
          viewer.play();
          let previous = await next();
          while (intervals.length < ${RAF} && viewer.transport().playing) {
            const now = await next();
            const elapsed = now - previous;
            intervals.push(elapsed);
            if (${UNPACED} && elapsed > 1000 / 240) {
              slowRaf.push({ time: viewer.transport().time, ms: elapsed });
            }
            previous = now;
          }
          viewer.pause();
          rafDiagnostics = viewer.diagnostics();
        }
        const durations = [];
        const slowTicks = [];
        const calls = ${CALLS};
        window.__rbViewer.setTime(${START_TIME});
        for (let i = 0; i < 120; i += 1) window.__rbViewer.tick(performance.now());
        const pausedStart = performance.now();
        for (let i = 0; i < calls; i += 1) {
          window.__rbViewer.tick(pausedStart + i * 0.01);
        }
        const pausedMs = performance.now() - pausedStart;

        window.__rbViewer.setTime(${START_TIME});
        window.__rbViewer.play();
        const playbackStart = performance.now();
        const base = performance.now();
        for (let i = 0; i < calls; i += 1) {
          const before = performance.now();
          const tick = viewer.tick(base + i * (1000 / 60));
          const elapsed = performance.now() - before;
          durations.push(elapsed);
          if (elapsed > 1000 / 240) slowTicks.push({ time: tick.transport.time, ms: elapsed });
          if (!tick.transport.playing) break;
        }
        const playbackMs = performance.now() - playbackStart;
        window.__rbViewer.pause();
        const playbackState = window.__rbViewer.state();
        await window.__rbViewer.setOptions('0x6b04d9dc', 0, true, 'game');
        const determinism = window.__rbViewer.runToEnd();
        return {
          schema: 3,
          external_library: ${Boolean(library)},
          sfx_loaded: viewer.audio().sfxLoaded,
          chart: ${JSON.stringify(DENSE ? 'dense.json' : CHART)},
          mode: playbackState.options.mode,
          start_time: ${START_TIME},
          backend: window.__rbViewer.backend(),
          calls,
          paused: { ms: pausedMs, calls_per_second: calls / pausedMs * 1000 },
          playback: { ms: playbackMs, ticks_per_second: durations.length / playbackMs * 1000, ...stats(durations) },
          slow_ticks: slowTicks.slice(0, 10),
          slow_raf: slowRaf.slice(0, 10),
          raf: intervals.length ? stats(intervals) : null,
          raf_diagnostics: rafDiagnostics,
          state: {
            frame: playbackState.frame,
            time: playbackState.time,
            visible: playbackState.visible,
          },
          determinism,
          diagnostics: window.__rbViewer.diagnostics(),
        };
      })()`,
    );
    console.log(JSON.stringify(result, null, 2));
  } finally {
    cdp.close();
    chrome.kill('SIGTERM');
    server.kill('SIGTERM');
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
