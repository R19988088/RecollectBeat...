// Canvas view for the viewer timeline.
//
// This module owns timeline geometry, density bars, A-B markers, playhead and hover feedback. It
// consumes a small page-owned snapshot and never mutates playback or viewer state directly.

import { binAtTime, timeAtX, xAtTime } from './timeline.mjs';
import { t } from './i18n.mjs';

const clamp = (value, lo, hi) => Math.min(hi, Math.max(lo, value));

// Repaint only after the playhead moved this far in device pixels. Comparing with the
// last painted position lets successive sub-threshold steps accumulate.
const PLAYHEAD_REDRAW_PX = 0.5;

function createBrowserLayer(width, height) {
  if (typeof OffscreenCanvas === 'function') return new OffscreenCanvas(width, height);
  if (typeof document === 'undefined' || typeof document.createElement !== 'function') return null;
  const canvas = document.createElement('canvas');
  canvas.width = width;
  canvas.height = height;
  return canvas;
}

function paintDensityLayer(ctx, geometry, color) {
  const { width, height, dpr, counts, bins, max, first, end, a, b } = geometry;
  ctx.fillStyle = '#14100a';
  ctx.fillRect(0, 0, width, height);
  if (a != null && b != null && b > a) {
    const x1 = xAtTime(a, width, first, end);
    const x2 = xAtTime(b, width, first, end);
    ctx.fillStyle = 'rgba(240, 200, 90, 0.12)';
    ctx.fillRect(x1, 0, x2 - x1, height);
  }
  ctx.fillStyle = color;
  const logMax = Math.log1p(Math.max(1, max));
  const baseline = height - 7 * dpr;
  const usable = Math.max(4 * dpr, baseline - 3 * dpr);
  const barWidth = width / bins;
  const gap = Math.min(dpr, barWidth * 0.35);
  for (let i = 0; i < bins; i += 1) {
    const count = counts[i];
    if (!count) continue;
    const norm = Math.log1p(count) / logMax;
    const barHeight = 2 * dpr + norm * usable;
    ctx.fillRect(i * barWidth, baseline - barHeight, Math.max(1, barWidth - gap), barHeight);
  }
}

export class TimelineView {
  constructor({
    canvas,
    wrap,
    tip,
    getSnapshot,
    setHoverTime,
    formatClock,
    onResize,
    windowRef = globalThis.window,
    createLayer = createBrowserLayer,
  }) {
    this.canvas = canvas;
    this.wrap = wrap;
    this.tip = tip;
    this.getSnapshot = getSnapshot;
    this.setHoverTime = setHoverTime;
    this.formatClock = formatClock;
    this.onResize = onResize;
    this.window = windowRef;
    this.createLayer = createLayer;
    this.dpr = null;
    this.previous = null;
    this.context = null;
    this.layers = null;
    this.layersUnavailable = false;
    this.forceDraw = false;
  }

  /// Bypass the movement threshold for the next draw while keeping the dirty-region cache.
  invalidate() {
    this.forceDraw = true;
  }

  resize() {
    const dpr = Math.min(this.window.devicePixelRatio || 1, 2);
    const width = Math.max(1, Math.round(this.wrap.clientWidth * dpr));
    const height = Math.max(1, Math.round(this.wrap.clientHeight * dpr));
    const sizeChanged = this.canvas.width !== width || this.canvas.height !== height;
    if (!sizeChanged && this.dpr === dpr) return;
    if (sizeChanged) {
      this.canvas.width = width;
      this.canvas.height = height;
    }
    this.dpr = dpr;
    this.previous = null;
    this.layers = null;
    this.layersUnavailable = false;
    this.forceDraw = false;
    this.onResize?.();
  }

  timeAt(event) {
    const snapshot = this.getSnapshot();
    const rect = this.wrap.getBoundingClientRect();
    return timeAtX(event.clientX - rect.left, rect.width, snapshot.first, snapshot.end);
  }

  updateTip(event) {
    const snapshot = this.getSnapshot();
    if (!snapshot.loaded) return;
    const rect = this.wrap.getBoundingClientRect();
    const x = clamp(event.clientX - rect.left, 0, rect.width);
    const hoverTime = timeAtX(x, rect.width, snapshot.first, snapshot.end);
    this.setHoverTime(hoverTime);
    let text = this.formatClock(hoverTime);
    if (snapshot.density?.counts?.length) {
      const bin = binAtTime(hoverTime, snapshot.first, snapshot.end, snapshot.density.counts.length);
      const count = snapshot.density.counts[bin];
      if (count) text = t('timeline.object_count', { clock: text, count });
    }
    this.tip.textContent = text;
    this.tip.style.left = `${clamp(x, 36, rect.width - 36)}px`;
    this.tip.classList.remove('hidden');
    this.draw();
  }

  hideTip() {
    this.setHoverTime(null);
    this.tip.classList.add('hidden');
    this.draw();
  }

  draw() {
    const snapshot = this.getSnapshot();
    const ctx = this.context ?? (this.context = this.canvas.getContext('2d'));
    if (!ctx) return;
    const width = this.canvas.width;
    const height = this.canvas.height;
    const dpr = Math.min(this.window.devicePixelRatio || 1, 2);
    if (!snapshot.density || !Array.isArray(snapshot.density.counts) || snapshot.density.counts.length === 0) {
      const prev = this.previous;
      if (!this.forceDraw && prev?.empty && prev.width === width && prev.height === height && prev.dpr === dpr) {
        return;
      }
      this.forceDraw = false;
      this.previous = { empty: true, width, height, dpr };
      this.layers = null;
      this.layersUnavailable = false;
      ctx.fillStyle = '#14100a';
      ctx.fillRect(0, 0, width, height);
      ctx.strokeStyle = '#3a2c14';
      ctx.lineWidth = Math.max(1, dpr);
      ctx.beginPath();
      ctx.moveTo(0, height / 2);
      ctx.lineTo(width, height / 2);
      ctx.stroke();
      return;
    }

    const counts = snapshot.density.counts;
    const bins = counts.length;
    const max = Math.max(1, snapshot.density.max || 1);
    const logMax = Math.log1p(max);
    const baseline = height - 7 * dpr;
    const usable = Math.max(4 * dpr, baseline - 3 * dpr);
    const barWidth = width / bins;
    const gap = Math.min(dpr, barWidth * 0.35);
    const playhead = xAtTime(snapshot.time, width, snapshot.first, snapshot.end);
    const hover = snapshot.timelineDragging ? null : snapshot.hoverTime;
    const { first, end, density } = snapshot;
    const { a, b } = snapshot.ab ?? {};
    const prev = this.previous;
    let left = 0;
    let right = width;
    const sameStatic = prev && prev.density === density && prev.bins === bins &&
      prev.max === max && prev.first === first && prev.end === end &&
      prev.width === width && prev.height === height && prev.dpr === dpr;
    const reuseLayers = sameStatic && prev.a === a && prev.b === b;
    // A changed density, viewport, hover marker or loop marker repaints in full.
    if (sameStatic &&
        prev.hover === hover && prev.a === a && prev.b === b) {
      if (!this.forceDraw && Math.abs(prev.playhead - playhead) < PLAYHEAD_REDRAW_PX) return;
      const margin = Math.ceil(Math.max(4 * dpr, barWidth)) + 1;
      left = Math.max(0, Math.floor(Math.min(prev.playhead, playhead)) - margin);
      right = Math.min(width, Math.ceil(Math.max(prev.playhead, playhead)) + margin);
    }
    this.forceDraw = false;
    this.previous = { density, bins, max, first, end, width, height, dpr, hover, a, b, playhead };
    let layers = this.layers;
    if (!reuseLayers || (!layers && !this.layersUnavailable)) {
      layers = this.buildLayers(density, counts, bins, max, first, end, width, height, dpr, a, b);
      this.layers = layers;
      this.layersUnavailable = layers === null;
    }
    const span = end - first;
    const splitBin = span > 0
      ? Math.floor(((snapshot.time - first) / span) * bins - 0.5 + 1e-9) + 1
      : (snapshot.time >= first ? bins : 0);
    const goldEnd = Math.min(right, Math.max(left, Math.floor(splitBin * barWidth)));
    const partial = left > 0 || right < width;
    const aX = a == null ? null : xAtTime(a, width, first, end);
    const bX = b == null ? null : xAtTime(b, width, first, end);
    const hoverX = hover == null ? null : xAtTime(hover, width, first, end);
    // A label can spill over the dirty edge even when its marker line is outside the region.
    const labelWidth = 10 * dpr;
    const aRange = aX == null ? null : [aX, Math.min(width - labelWidth, aX + 4 * dpr) + labelWidth];
    const bStart = bX == null ? null : Math.max(0, bX - 12 * dpr);
    const bRange = bX == null ? null : [Math.min(bX, bStart), Math.max(bX + 2 * dpr, bStart + labelWidth)];
    const hoverRange = hoverX == null ? null : [hoverX, hoverX + Math.max(1, dpr)];
    const inDirty = range => range != null && (!partial || (range[1] > left && range[0] < right));
    const clipMarkers = partial && [aRange, bRange, hoverRange].some(
      range => inDirty(range) && (range[0] < left || range[1] > right)
    );
    const drawMarkers = () => {
      if (inDirty(aRange)) {
        ctx.fillStyle = '#8cd060';
        ctx.fillRect(aX, 0, 2 * dpr, height);
        ctx.font = `${10 * dpr}px monospace`;
        ctx.fillText('A', Math.min(width - 10 * dpr, aX + 4 * dpr), 11 * dpr);
      }
      if (inDirty(bRange)) {
        ctx.fillStyle = '#ff7a6b';
        ctx.fillRect(bX, 0, 2 * dpr, height);
        ctx.font = `${10 * dpr}px monospace`;
        ctx.fillText('B', Math.max(0, bX - 12 * dpr), 11 * dpr);
      }
      if (inDirty(hoverRange)) {
        ctx.fillStyle = 'rgba(255,255,255,0.16)';
        ctx.fillRect(hoverX, 0, Math.max(1, dpr), height);
      }
      ctx.fillStyle = '#ffe9a8';
      ctx.fillRect(playhead - Math.max(1, dpr), 0, Math.max(2, 2 * dpr), height);
      ctx.beginPath();
      ctx.moveTo(playhead - 4 * dpr, 0);
      ctx.lineTo(playhead + 4 * dpr, 0);
      ctx.lineTo(playhead, 5 * dpr);
      ctx.closePath();
      ctx.fill();
    };
    if (layers) {
      ctx.drawImage(layers.dark, left, 0, right - left, height, left, 0, right - left, height);
      const goldWidth = goldEnd - left;
      if (goldWidth > 0) {
        ctx.drawImage(layers.gold, left, 0, goldWidth, height, left, 0, goldWidth, height);
      }
    } else {
      ctx.fillStyle = '#14100a';
      ctx.fillRect(left, 0, right - left, height);
      if (aX != null && bX != null && b > a) {
        const x1 = Math.max(left, aX);
        const x2 = Math.min(right, bX);
        if (x2 > x1) {
          ctx.fillStyle = 'rgba(240, 200, 90, 0.12)';
          ctx.fillRect(x1, 0, x2 - x1, height);
        }
      }
      const startBin = Math.max(0, Math.floor((left - 1) / barWidth) - 1);
      const endBin = Math.min(bins, Math.ceil(right / barWidth));
      for (let i = startBin; i < endBin; i += 1) {
        const count = counts[i];
        if (!count) continue;
        const time = first + ((i + 0.5) / bins) * (end - first);
        const norm = Math.log1p(count) / logMax;
        const barHeight = 2 * dpr + norm * usable;
        const x = i * barWidth;
        ctx.fillStyle = time <= snapshot.time ? '#f0c55e' : '#4a3a1c';
        ctx.fillRect(x, baseline - barHeight, Math.max(1, barWidth - gap), barHeight);
      }
    }
    if (clipMarkers) {
      ctx.save();
      ctx.beginPath();
      ctx.rect(left, 0, right - left, height);
      ctx.clip();
      try {
        drawMarkers();
      } finally {
        ctx.restore();
      }
    } else {
      drawMarkers();
    }
  }

  buildLayers(density, counts, bins, max, first, end, width, height, dpr, a, b) {
    if (!this.createLayer) return null;
    try {
      const dark = this.createLayer(width, height);
      const gold = this.createLayer(width, height);
      if (!dark || !gold) return null;
      if (dark.width !== width) dark.width = width;
      if (dark.height !== height) dark.height = height;
      if (gold.width !== width) gold.width = width;
      if (gold.height !== height) gold.height = height;
      const darkContext = dark.getContext('2d');
      const goldContext = gold.getContext('2d');
      if (!darkContext || !goldContext) return null;
      const geometry = { width, height, dpr, counts, bins, max, first, end, a, b };
      // Both layers are opaque, so blitting the gold prefix replaces the dark pixels entirely.
      paintDensityLayer(darkContext, geometry, '#4a3a1c');
      paintDensityLayer(goldContext, geometry, '#f0c55e');
      return { density, bins, max, first, end, width, height, dpr, a, b, dark, gold };
    } catch {
      return null;
    }
  }
}
