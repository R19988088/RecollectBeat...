// DOM projection for viewer playback state.
//
// The page owns playback and viewer state transitions. This module owns formatting and projection
// of transport, HUD, mode, chart information, track labels and transient status messages.

export function formatTime(time) {
  const negative = time < 0;
  let ms = Math.round(Math.abs(time) * 1000);
  const minutes = Math.floor(ms / 60000);
  ms -= minutes * 60000;
  const seconds = Math.floor(ms / 1000);
  const millis = ms % 1000;
  return `${negative ? '-' : ''}${String(minutes).padStart(2, '0')}:${String(seconds).padStart(2, '0')}.${String(millis).padStart(3, '0')}`;
}

export function formatClock(time) {
  const negative = time < 0;
  let cs = Math.round(Math.abs(time) * 100);
  const minutes = Math.floor(cs / 6000);
  cs -= minutes * 6000;
  const seconds = Math.floor(cs / 100);
  const centis = cs % 100;
  return `${negative ? '-' : ''}${minutes}:${String(seconds).padStart(2, '0')}.${String(centis).padStart(2, '0')}`;
}

export function errorText(error) {
  const text = typeof error === 'string' ? error : error?.message ?? String(error);
  return text.split('\n')[0];
}

const MODE_LABELS = Object.freeze({
  auto: '自动',
  game: '游玩',
  preview: '预览',
});

function modeLabel(mode) {
  return MODE_LABELS[mode] ?? mode;
}

function setTextIfChanged(element, value) {
  if (!element) return;
  const text = String(value);
  if (element.textContent !== text) element.textContent = text;
}

function setDisabledIfChanged(element, disabled) {
  if (!element) return;
  const next = Boolean(disabled);
  if (element.disabled !== next) element.disabled = next;
}

function setClassIfChanged(element, name, enabled) {
  if (!element?.classList) return;
  const next = Boolean(enabled);
  if (element.classList.contains(name) !== next) element.classList.toggle(name, next);
}

function setAttributeIfChanged(element, name, value) {
  if (!element) return;
  const text = String(value);
  if (element.getAttribute(name) !== text) element.setAttribute(name, text);
}

export class PlaybackView {
  constructor({ elements, diffNames, windowRef = globalThis.window }) {
    this.elements = elements;
    this.diffNames = diffNames;
    this.window = windowRef;
    this.statusTimer = 0;
    this.lastStatus = '';
  }

  updateTransport({ loaded, playing, time, end, density, ab }) {
    setClassIfChanged(this.elements.empty, 'hidden', loaded);
    setDisabledIfChanged(this.elements.playPause, !loaded);
    setDisabledIfChanged(this.elements.restart, !loaded);
    setDisabledIfChanged(this.elements.stop, !loaded);
    setDisabledIfChanged(this.elements.abLoop, !loaded);
    setTextIfChanged(this.elements.playPause, playing ? '❚❚' : '▶');
    setAttributeIfChanged(this.elements.playPause, 'aria-label', playing ? '暂停' : '播放');
    setClassIfChanged(this.elements.abLoop, 'on', ab.a != null && ab.b != null);
    setTextIfChanged(this.elements.timeLabel, `${formatClock(time)} / ${formatClock(end)}`);
    setTextIfChanged(
      this.elements.timelineStats,
      density ? `${density.bins} 分段 · ${density.total} 音符` : '—',
    );
  }

  updateFps(fps) {
    setTextIfChanged(this.elements.hudFps, Math.round(fps) + ' fps');
  }

  updateMode({ mode, loaded }) {
    setDisabledIfChanged(this.elements.showOpponent, mode === 'preview');
    setDisabledIfChanged(this.elements.runToEnd, !loaded || mode === 'preview');
    setTextIfChanged(this.elements.modeBadge, modeLabel(mode));
    setClassIfChanged(this.elements.modeBadge, 'accent', mode !== 'preview');
    setTextIfChanged(
      this.elements.modeHint,
      mode === 'auto'
        ? '自动全 JUST 演示，用于预览与核对。'
        : mode === 'game'
          ? '播放时可点按、长按与滑动游玩。'
          : '仅静态显示全部音符，不判定不消失。',
    );
  }

  updateTrackLabel({ trackMeta, loaded }) {
    if (trackMeta) {
      const diff = trackMeta.diff
        ? ` · ${this.diffNames[trackMeta.diff] || trackMeta.diff}${trackMeta.level != null ? ' ' + trackMeta.level : ''}`
        : '';
      setTextIfChanged(this.elements.trackTitle, trackMeta.title + diff);
      setTextIfChanged(
        this.elements.trackSub,
        [trackMeta.artist, trackMeta.id, trackMeta.path].filter(Boolean).join(' · '),
      );
      setTextIfChanged(this.elements.hudTrack, trackMeta.title + diff);
    } else if (loaded) {
      setTextIfChanged(this.elements.trackTitle, loaded.name);
      setTextIfChanged(
        this.elements.trackSub,
        `${loaded.info.notes} 个音符 · ${formatClock(loaded.end_time - loaded.first_time)}`,
      );
      setTextIfChanged(this.elements.hudTrack, loaded.name);
    } else {
      setTextIfChanged(this.elements.trackTitle, '未载入谱面');
      setTextIfChanged(this.elements.trackSub, '请从左侧选择乐曲');
      setTextIfChanged(this.elements.hudTrack, '');
    }
  }

  updateInfo(loaded) {
    const info = loaded.info;
    const list = this.elements.chartInfo;
    list.replaceChildren();
    const add = (label, value) => {
      const dt = list.ownerDocument.createElement('dt');
      dt.textContent = label;
      const dd = list.ownerDocument.createElement('dd');
      dd.textContent = value;
      list.append(dt, dd);
    };

    add('文件', loaded.name);
    add('时长', `${(info.length_ms / 1000).toFixed(2)} 秒`);
    add('音符', `${info.notes}（普通 ${info.kinds.tap} / 长条 ${info.kinds.long} / 滑动 ${info.kinds.slide} / 开关 ${info.kinds.switch_long}）`);
    add('两侧分布', `side 0: ${info.sides[0]} · side 1: ${info.sides[1]}`);
    add('顶部音符', String(info.top));
    add('源 / 反弹', `${info.sources} / ${info.reflected}`);
    add('随机轨道', String(info.random_lane));
    add('BPM', `${info.start_bpm}（${info.min_bpm}–${info.max_bpm}）`);
    add('变速事件', `BPM ${info.bpm_changes} · 时间标记 ${info.time_markers}`);
    add('SO 点', String(info.so_points));
    add('种子 / 游玩侧', `${loaded.options.seed_hex} / ${loaded.options.player_side === 0 ? '红侧' : '蓝侧'}`);

    if (info.has_switch_long) {
      setTextIfChanged(
        this.elements.type4Warn,
        '含开关长条，按单源规格模拟。',
      );
      setClassIfChanged(this.elements.type4Warn, 'hidden', false);
    } else {
      setClassIfChanged(this.elements.type4Warn, 'hidden', true);
    }
  }

  updateHud({ hud, loaded, playing, time, end, density, ab }) {
    if (!loaded || !hud?.loaded) {
      this.updateTransport({ loaded: Boolean(loaded), playing, time, end, density, ab });
      return;
    }
    setTextIfChanged(this.elements.hudTime, formatTime(time));
    setTextIfChanged(
      this.elements.hudSub,
      `第 ${hud.frame} 帧 · BPM ${Number.isFinite(hud.bpm) ? hud.bpm.toFixed(2) : '—'} · ${playing ? '播放中' : '已暂停'}`,
    );
    const local = hud.visible?.local ?? 0;
    const opponent = hud.visible?.opponent ?? 0;
    setTextIfChanged(this.elements.hudNotes, `可见 ${local + opponent}`);
    setTextIfChanged(this.elements.hash, hud.hash || '—');
    setTextIfChanged(this.elements.events, hud.game ? String(hud.game.events) : '—');
    setTextIfChanged(this.elements.modeBadge, modeLabel(hud.options.mode));
    this.updateTransport({ loaded: true, playing, time, end, density, ab });
  }

  setStatus(text, error = false, hold = false) {
    const box = this.elements.status;
    this.lastStatus = text ?? '';
    this.window.clearTimeout(this.statusTimer);
    if (!text) {
      setClassIfChanged(box, 'hidden', true);
      return;
    }
    setTextIfChanged(box, text);
    setClassIfChanged(box, 'hidden', false);
    setClassIfChanged(box, 'error', error);
    this.statusTimer = this.window.setTimeout(() => box.classList.add('hidden'), hold ? 8000 : 3200);
  }

  status() {
    return this.lastStatus;
  }
}
