// DOM projection for viewer playback state.
//
// The page owns playback and viewer state transitions. This module owns formatting and projection
// of transport, HUD, mode, chart information, track labels and transient status messages.

import { t } from './i18n.mjs';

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

const MODE_KEYS = Object.freeze({
  auto: 'playback.mode_auto',
  game: 'playback.mode_game',
  preview: 'playback.mode_preview',
});

function modeLabel(mode) {
  return MODE_KEYS[mode] ? t(MODE_KEYS[mode]) : mode;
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

  updateTransport({ loaded, playing, time, end, density, ab, canPlay = loaded }) {
    setClassIfChanged(this.elements.empty, 'hidden', loaded);
    setDisabledIfChanged(this.elements.playPause, !canPlay);
    setDisabledIfChanged(this.elements.restart, !loaded);
    setDisabledIfChanged(this.elements.stop, !loaded);
    setDisabledIfChanged(this.elements.abLoop, !loaded);
    setTextIfChanged(this.elements.playPause, playing ? '❚❚' : '▶');
    setAttributeIfChanged(
      this.elements.playPause,
      'aria-label',
      t(playing ? 'playback.pause_aria' : 'playback.play_aria'),
    );
    setClassIfChanged(this.elements.abLoop, 'on', ab.a != null && ab.b != null);
    setTextIfChanged(this.elements.timeLabel, `${formatClock(time)} / ${formatClock(end)}`);
    setTextIfChanged(
      this.elements.timelineStats,
      density ? t('playback.timeline_stats', { bins: density.bins, total: density.total }) : '—',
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
    const hintKey = mode === 'auto'
      ? 'playback.mode_auto_hint'
      : mode === 'game'
        ? 'playback.mode_game_hint'
        : 'playback.mode_preview_hint';
    setTextIfChanged(this.elements.modeHint, t(hintKey));
  }

  updateTrackLabel({ trackMeta, loaded }) {
    if (trackMeta) {
      let title = trackMeta.title;
      if (trackMeta.diff) {
        const difficulty = this.diffNames[trackMeta.diff] || trackMeta.diff;
        title = trackMeta.level != null
          ? t('playback.track_title_level', { title: trackMeta.title, difficulty, level: trackMeta.level })
          : t('playback.track_title_diff', { title: trackMeta.title, difficulty });
      }
      setTextIfChanged(this.elements.trackTitle, title);
      setTextIfChanged(
        this.elements.trackSub,
        [trackMeta.artist, trackMeta.id, trackMeta.path].filter(Boolean).join(' · '),
      );
      setTextIfChanged(this.elements.hudTrack, title);
    } else if (loaded) {
      setTextIfChanged(this.elements.trackTitle, loaded.name);
      setTextIfChanged(
        this.elements.trackSub,
        t('playback.track_sub_loaded', {
          count: loaded.info.notes,
          duration: formatClock(loaded.end_time - loaded.first_time),
        }),
      );
      setTextIfChanged(this.elements.hudTrack, loaded.name);
    } else {
      setTextIfChanged(this.elements.trackTitle, t('playback.track_unloaded'));
      setTextIfChanged(this.elements.trackSub, t('playback.track_select'));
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

    add(t('chart_info.file'), loaded.name);
    add(t('chart_info.duration'), t('chart_info.duration_value', { seconds: (info.length_ms / 1000).toFixed(2) }));
    add(
      t('chart_info.notes'),
      t('chart_info.notes_value', {
        total: info.notes,
        tap: info.kinds.tap,
        long: info.kinds.long,
        slide: info.kinds.slide,
        switch_long: info.kinds.switch_long,
      }),
    );
    add(t('chart_info.sides'), t('chart_info.sides_value', { local: info.sides[0], opponent: info.sides[1] }));
    add(t('chart_info.top'), String(info.top));
    add(t('chart_info.reflections'), `${info.sources} / ${info.reflected}`);
    add(t('chart_info.random_lane'), String(info.random_lane));
    add('BPM', t('chart_info.bpm_range', { start: info.start_bpm, min: info.min_bpm, max: info.max_bpm }));
    add(
      t('chart_info.bpm_changes'),
      t('chart_info.bpm_changes_value', { changes: info.bpm_changes, markers: info.time_markers }),
    );
    add(t('chart_info.so_points'), String(info.so_points));
    add(
      t('chart_info.seed_side'),
      t('chart_info.seed_side_value', {
        seed: loaded.options.seed_hex,
        side: t(loaded.options.player_side === 0 ? 'settings.side_red' : 'settings.side_blue'),
      }),
    );

    if (info.has_switch_long) {
      setTextIfChanged(
        this.elements.type4Warn,
        t('chart_info.type4_warn'),
      );
      setClassIfChanged(this.elements.type4Warn, 'hidden', false);
    } else {
      setClassIfChanged(this.elements.type4Warn, 'hidden', true);
    }
  }

  updateHud({ hud, loaded, playing, time, end, density, ab, canPlay = loaded }) {
    if (!loaded || !hud?.loaded) {
      setTextIfChanged(this.elements.hudSub, t('playback.hud_idle_sub'));
      setTextIfChanged(this.elements.hudNotes, t('playback.hud_idle_notes'));
      this.updateTransport({ loaded: Boolean(loaded), playing, time, end, density, ab, canPlay });
      return;
    }
    setTextIfChanged(this.elements.hudTime, formatTime(time));
    setTextIfChanged(
      this.elements.hudSub,
      t('playback.hud_sub', {
        frame: hud.frame,
        bpm: Number.isFinite(hud.bpm) ? hud.bpm.toFixed(2) : '—',
        state: t(playing ? 'playback.hud_playing' : 'playback.hud_paused'),
      }),
    );
    const local = hud.visible?.local ?? 0;
    const opponent = hud.visible?.opponent ?? 0;
    setTextIfChanged(this.elements.hudNotes, t('playback.hud_visible', { count: local + opponent }));
    setTextIfChanged(this.elements.hash, hud.hash || '—');
    setTextIfChanged(this.elements.events, hud.game ? String(hud.game.events) : '—');
    setTextIfChanged(this.elements.modeBadge, modeLabel(hud.options.mode));
    this.updateTransport({ loaded: true, playing, time, end, density, ab, canPlay });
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

  // Re-render visible status text without changing visibility or restarting the hide timer.
  refreshStatus(text, error = false) {
    const box = this.elements.status;
    if (!box || !text) return;
    this.lastStatus = text;
    if (box.classList?.contains?.('hidden')) return;
    setTextIfChanged(box, text);
    setClassIfChanged(box, 'error', error);
  }

  status() {
    return this.lastStatus;
  }
}
