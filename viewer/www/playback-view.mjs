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
      density ? `${density.bins} bins · ${density.total} objects` : '—',
    );
  }

  updateFps(fps) {
    setTextIfChanged(this.elements.hudFps, Math.round(fps) + ' fps');
  }

  updateMode({ mode, loaded }) {
    setDisabledIfChanged(this.elements.showOpponent, mode === 'preview');
    setDisabledIfChanged(this.elements.runToEnd, !loaded || mode === 'preview');
    setTextIfChanged(this.elements.modeBadge, mode);
    setClassIfChanged(this.elements.modeBadge, 'accent', mode !== 'preview');
    setTextIfChanged(
      this.elements.modeHint,
      mode === 'auto'
        ? 'AutoPlay：双侧对象都在到达帧判定为 JUST，长条/开关长条全程保持，分数与量表按完美演奏累计；默认模式，用于预览和与原版对拍。'
        : mode === 'game'
          ? '播放时可在判定位置点按、长按和滑动。对手默认准时击打。'
          : '仅用于读谱：所有对象按谱面 start 生成，不判定、不消失，双侧同时绘制；不代表游戏规则。',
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
        `type ${loaded.info.format_type} · ${loaded.info.notes} objects · ${formatClock(loaded.end_time - loaded.first_time)}`,
      );
      setTextIfChanged(this.elements.hudTrack, loaded.name);
    } else {
      setTextIfChanged(this.elements.trackTitle, '未载入谱面');
      setTextIfChanged(this.elements.trackSub, '从左侧曲库选择一首歌');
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
    add('格式', `type ${info.format_type} · ${(info.length_ms / 1000).toFixed(2)} s`);
    add('对象', `${info.notes}（tap ${info.kinds.tap} / long ${info.kinds.long} / slide ${info.kinds.slide} / switch ${info.kinds.switch_long}）`);
    add('两侧', `side 0: ${info.sides[0]} · side 1: ${info.sides[1]}`);
    add('顶部', String(info.top));
    add('源 / 反弹', `${info.sources} / ${info.reflected}`);
    add('随机 lane', String(info.random_lane));
    add('BPM', `${info.start_bpm} 起始 · ${info.min_bpm}–${info.max_bpm}`);
    add('事件', `BPM ${info.bpm_changes} · 时间标记 ${info.time_markers}`);
    add('SO 点', String(info.so_points));
    add('种子 / 本地侧', `${loaded.options.seed_hex} / side ${loaded.options.player_side}`);

    if (info.has_switch_long) {
      setTextIfChanged(
        this.elements.type4Warn,
        '含 type 4 开关长条：模拟器按单源描述实现，尚无原版对拍样本；参考模拟器 rbsimulator 把 type 4 当作滑动。',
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
      `frame ${hud.frame} · BPM ${Number.isFinite(hud.bpm) ? hud.bpm.toFixed(2) : '—'} · ${playing ? 'playing' : 'paused'}`,
    );
    const local = hud.visible?.local ?? 0;
    const opponent = hud.visible?.opponent ?? 0;
    setTextIfChanged(this.elements.hudNotes, `visible ${local + opponent}`);
    setTextIfChanged(this.elements.hash, hud.hash || '—');
    setTextIfChanged(this.elements.events, hud.game ? String(hud.game.events) : '—');
    setTextIfChanged(this.elements.modeBadge, hud.options.mode);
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
