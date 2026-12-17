// Timing-deviation HUD and calibration panel for the web viewer.
//
// TimingRunState is DOM-free so Node tests can drive every audio-event transition. TimingView is
// the DOM adapter and never touches the document at module load time.

import { t } from './i18n.mjs';
import { AUDIO_OFFSET_MAX_MS, AUDIO_OFFSET_MIN_MS } from './audio-view.mjs';

export const SHOW_TIMING_KEY = 'recollectbeat.showTiming';

const END_TOLERANCE_S = 0.25;

const clamp = (value, lo, hi) => Math.min(hi, Math.max(lo, value));

export function normalizeShowTiming(value) {
  if (typeof value === 'boolean') return value;
  if (typeof value === 'number') return value !== 0;
  if (typeof value === 'string') {
    const text = value.trim().toLowerCase();
    if (text === 'false' || text === '0') return false;
    if (text === 'true' || text === '1') return true;
  }
  return true;
}

export function formatTimingMs(value) {
  if (value == null || !Number.isFinite(Number(value))) return '—';
  const rounded = Math.round(Number(value) * 10) / 10;
  if (rounded === 0) return '0.0';
  return `${rounded > 0 ? '+' : '-'}${Math.abs(rounded).toFixed(1)}`;
}

/// Suggested absolute offset (ms) for a ready calibration and the native run baseline.
export function suggestOffsetMs(calibration, runOffsetMs) {
  if (!calibration || calibration.status !== 'ready') return null;
  if (runOffsetMs == null || !Number.isFinite(Number(runOffsetMs))) return null;
  const delta = Number(calibration.delta_ms);
  if (!Number.isFinite(delta)) return null;
  return clamp(
    Math.round(Number(runOffsetMs) + delta),
    AUDIO_OFFSET_MIN_MS,
    AUDIO_OFFSET_MAX_MS,
  );
}

/// Per-run timing audit state: tracks the baseline, audio identity and contamination.
export class TimingRunState {
  constructor() {
    this.reset();
  }

  reset() {
    this.runStarted = false;
    this.runOffsetMs = null;
    this.contaminated = false;
    this.audioDriven = false;
    this.audioId = null;
    this.audioEnded = false;
    this.samplesAtEnd = null;
  }

  startNew({ offsetMs = 0, audioId = null, driving = false } = {}) {
    this.runStarted = true;
    this.contaminated = false;
    this.runOffsetMs = Number(offsetMs);
    this.audioId = audioId ?? null;
    this.audioDriven = Boolean(driving);
    this.audioEnded = false;
    this.samplesAtEnd = null;
  }

  resume({ offsetMs = 0, audioId = null, driving = false } = {}) {
    if (!this.runStarted) {
      this.startNew({ offsetMs, audioId, driving });
      return;
    }
    const nextId = audioId ?? null;
    const reportedDriving = Boolean(driving);
    // A clean natural end leaves the source stopped at the tail; pausing and resuming there
    // has no source to restart. Do not let that expected driving=false invalidate the samples
    // collected while audio drove the run.
    const nextDriving =
      this.audioEnded && !reportedDriving ? this.audioDriven : reportedDriving;
    if (
      Number(offsetMs) !== this.runOffsetMs ||
      nextId !== this.audioId ||
      nextDriving !== this.audioDriven
    ) {
      this.contaminated = true;
    }
    this.audioId = nextId;
    this.audioDriven = nextDriving;
  }

  noteOffsetChange(offsetMs, { live = false } = {}) {
    // Any live offset change relative to the run baseline invalidates the whole run's mixed
    // samples; calibration is disabled (mixed_offset) rather than emitting misleading deltas.
    if (this.runStarted && live && Number(offsetMs) !== this.runOffsetMs) {
      this.contaminated = true;
    }
  }

  noteAudioEvent(event, { playing = false, stateTime = 0, samples = 0 } = {}) {
    if (!event) return;
    if (event.type === 'buffer' || event.type === 'clear') {
      if (!this.runStarted) return;
      const resource = event.resource ?? {};
      const id = resource.id ?? null;
      if (id !== this.audioId) {
        this.contaminated = true;
        this.audioId = id;
        this.audioEnded = false;
        this.audioDriven =
          event.type === 'clear' ? false : Boolean(event.driving) && Boolean(resource.hasBuffer);
      }
      return;
    }
    if (event.type === 'context') {
      if (!this.runStarted || !playing) return;
      const driving = Boolean(event.driving);
      if (driving !== this.audioDriven) {
        this.contaminated = true;
        this.audioDriven = driving;
      }
      return;
    }
    if (event.type === 'source') {
      if (!this.runStarted) return;
      if (event.reason === 'restart' || event.reason === 'stopped') return;
      if (event.reason === 'natural') {
        const resource = event.resource ?? {};
        const endChartTime = resource.endChartTime;
        const nearEnd =
          endChartTime != null &&
          Number.isFinite(stateTime) &&
          stateTime >= endChartTime - END_TOLERANCE_S;
        if (nearEnd) {
          this.audioEnded = true;
          this.samplesAtEnd = Number.isFinite(samples) ? samples : 0;
        } else {
          this.contaminated = true;
          this.audioDriven = false;
        }
      }
      return;
    }
    if (event.type === 'clock') {
      if (!this.runStarted || !playing) return;
      const resource = event.resource ?? {};
      const endChartTime = resource.endChartTime;
      if (this.audioEnded && endChartTime != null && stateTime >= endChartTime) return;
      if (
        !this.audioEnded &&
        endChartTime != null &&
        stateTime < endChartTime - END_TOLERANCE_S &&
        !event.driving
      ) {
        this.contaminated = true;
        this.audioDriven = false;
      }
    }
  }

  observeSamples(samples) {
    if (!this.runStarted || !this.audioEnded) return;
    const count = Number.isFinite(Number(samples)) ? Number(samples) : 0;
    if (this.samplesAtEnd == null) {
      this.samplesAtEnd = count;
      return;
    }
    if (count > this.samplesAtEnd) {
      this.contaminated = true;
      this.audioDriven = false;
    }
  }

  snapshot() {
    return {
      runStarted: this.runStarted,
      runOffsetMs: this.runOffsetMs,
      contaminated: this.contaminated,
      audioDriven: this.audioDriven,
      audioId: this.audioId,
      audioEnded: this.audioEnded,
      samplesAtEnd: this.samplesAtEnd,
    };
  }
}

function setTextIfChanged(element, value) {
  if (!element) return;
  const text = String(value);
  if (element.textContent !== text) element.textContent = text;
}

function setHidden(element, hidden) {
  if (!element) return;
  const next = Boolean(hidden);
  if (element.classList?.contains?.('hidden') === next) return;
  if (next) element.classList?.add?.('hidden');
  else element.classList?.remove?.('hidden');
}

function setDisabled(element, disabled) {
  if (!element) return;
  const next = Boolean(disabled);
  if (element.disabled !== next) element.disabled = next;
}

export class TimingView {
  constructor({
    controls,
    storage = safeStorage(),
    getOffsetMs,
    getRunOffsetMs = () => null,
    getCalibration = () => null,
    getRunStarted = () => true,
    onApplyOffset = () => {},
    onShowTimingChange = () => {},
  }) {
    this.controls = controls;
    this.storage = storage;
    this.getOffsetMs = getOffsetMs;
    this.getRunOffsetMs = getRunOffsetMs;
    this.getCalibration = getCalibration;
    this.getRunStarted = getRunStarted;
    this.onApplyOffset = onApplyOffset;
    this.onShowTimingChange = onShowTimingChange;
    this.showTiming = true;
    this.applied = false;
    this.appliedTargetMs = null;
    this.ignored = false;
    this.lastState = null;
  }

  start() {
    let stored = null;
    try {
      stored = this.storage?.getItem?.(SHOW_TIMING_KEY) ?? null;
    } catch {
      stored = null;
    }
    this.setShowTiming(stored, { persist: false, source: 'storage' });
    return this.showTiming;
  }

  setShowTiming(value, { persist = true, source = 'user' } = {}) {
    const enabled = normalizeShowTiming(value);
    this.showTiming = enabled;
    if (this.controls.showTiming) {
      if (this.controls.showTiming.checked !== enabled) this.controls.showTiming.checked = enabled;
    }
    if (persist) {
      try {
        this.storage?.setItem?.(SHOW_TIMING_KEY, String(enabled));
      } catch {
        // Storage may be blocked; the in-memory preference still applies.
      }
    }
    this.onShowTimingChange?.(enabled, { source });
    if (this.lastState) this.updateHud(this.lastState);
    return enabled;
  }

  resetRun() {
    this.applied = false;
    this.appliedTargetMs = null;
    this.ignored = false;
  }

  refreshLocalized() {
    if (this.lastState) this.updateHud(this.lastState);
    else {
      setTextIfChanged(this.controls.applySuggestion, t('timing.calibration_apply'));
      setTextIfChanged(this.controls.dismissSuggestion, t('timing.calibration_dismiss'));
    }
  }

  bind() {
    this.controls.showTiming?.addEventListener?.('change', () => {
      this.setShowTiming(this.controls.showTiming.checked, { persist: true, source: 'user' });
    });
    this.controls.applySuggestion?.addEventListener?.('click', () => {
      const target = this.suggestedTarget();
      if (target == null) return;
      this.applied = true;
      this.appliedTargetMs = target;
      this.ignored = false;
      this.onApplyOffset(target);
      if (this.lastState) this.updateHud(this.lastState);
    });
    this.controls.dismissSuggestion?.addEventListener?.('click', () => {
      this.ignored = true;
      if (this.lastState) this.updateHud(this.lastState);
    });
  }

  suggestedTarget() {
    const calibration = this.getCalibration?.();
    const runOffset = this.getRunOffsetMs?.();
    return suggestOffsetMs(calibration, runOffset);
  }

  hideAll() {
    setHidden(this.controls.hudTiming, true);
    setHidden(this.controls.calibrationBody, true);
    setTextIfChanged(this.controls.hudTiming, '');
    setTextIfChanged(this.controls.calibrationStatus, '');
    setTextIfChanged(this.controls.calibrationSuggestion, '');
    setHidden(this.controls.calibrationSuggestion, true);
    setHidden(this.controls.applySuggestion, true);
    setHidden(this.controls.dismissSuggestion, true);
    setDisabled(this.controls.applySuggestion, true);
    setDisabled(this.controls.dismissSuggestion, true);
  }

  updateHud({ hud, loaded, playing, timing } = {}) {
    this.lastState = { hud, loaded, playing, timing };
    setTextIfChanged(this.controls.applySuggestion, t('timing.calibration_apply'));
    setTextIfChanged(this.controls.dismissSuggestion, t('timing.calibration_dismiss'));
    if (!loaded || !hud?.loaded || hud.options?.mode !== 'game' || !this.showTiming) {
      this.hideAll();
      return;
    }
    setHidden(this.controls.calibrationBody, false);
    const runStarted = Boolean(this.getRunStarted?.());
    if (!runStarted || !timing) {
      setHidden(this.controls.hudTiming, true);
      setTextIfChanged(this.controls.hudTiming, '');
      setTextIfChanged(this.controls.calibrationStatus, t('timing.calibration_empty'));
      setTextIfChanged(this.controls.calibrationSuggestion, '');
      setHidden(this.controls.calibrationSuggestion, true);
      setHidden(this.controls.applySuggestion, true);
      setHidden(this.controls.dismissSuggestion, true);
      setDisabled(this.controls.applySuggestion, true);
      setDisabled(this.controls.dismissSuggestion, true);
      return;
    }
    const samples = Number(timing.samples ?? 0);
    setHidden(this.controls.hudTiming, false);
    if (samples > 0) {
      if (timing.last_ms != null) {
        setTextIfChanged(
          this.controls.hudTiming,
          t('timing.hud', {
            last: formatTimingMs(timing.last_ms),
            mean: formatTimingMs(timing.mean_ms),
            samples,
          }),
        );
      } else {
        setTextIfChanged(
          this.controls.hudTiming,
          t('timing.hud_summary', {
            mean: formatTimingMs(timing.mean_ms),
            median: formatTimingMs(timing.median_ms),
            samples,
          }),
        );
      }
      setTextIfChanged(
        this.controls.calibrationStatus,
        t('timing.calibration_summary', {
          mean: formatTimingMs(timing.mean_ms),
          median: formatTimingMs(timing.median_ms),
          early: timing.early ?? 0,
          on_time: timing.on_time ?? 0,
          late: timing.late ?? 0,
          samples,
        }),
      );
    } else {
      setTextIfChanged(this.controls.hudTiming, t('timing.hud_empty'));
      setTextIfChanged(this.controls.calibrationStatus, t('timing.hud_empty'));
    }

    setHidden(this.controls.calibrationSuggestion, true);
    setHidden(this.controls.applySuggestion, true);
    setHidden(this.controls.dismissSuggestion, true);
    setDisabled(this.controls.applySuggestion, true);
    setDisabled(this.controls.dismissSuggestion, true);
    setTextIfChanged(this.controls.calibrationSuggestion, '');

    const current = Number(this.getOffsetMs?.() ?? 0);
    const calibration = this.getCalibration?.();
    if (
      calibration?.status === 'mixed_offset' &&
      this.applied &&
      this.appliedTargetMs != null &&
      current === this.appliedTargetMs
    ) {
      // The explicit Apply confirmation stays visible in the panel, while the run remains
      // mixed_offset and never emits further (misleading) calibration suggestions.
      this.showMessage(t('timing.calibration_applied', { offset: current }));
      return;
    }
    if (!calibration) return;
    if (calibration.status === 'no_audio') {
      this.showMessage(t('timing.calibration_no_audio'));
      return;
    }
    if (calibration.status === 'mixed_offset') {
      this.showMessage(t('timing.calibration_mixed_offset'));
      return;
    }
    if (calibration.status === 'insufficient') {
      this.showMessage(
        t('timing.calibration_short', {
          samples,
          min: timing.min_samples ?? 50,
        }),
      );
      return;
    }
    if (calibration.status !== 'ready') return;
    const target = suggestOffsetMs(calibration, this.getRunOffsetMs?.());
    if (target == null) return;
    const raw = Number(this.getRunOffsetMs()) + Number(calibration.delta_ms);
    if (this.applied && target === current) {
      this.appliedTargetMs = target;
      this.showMessage(t('timing.calibration_applied', { offset: current }));
      return;
    }
    if (this.ignored) return;
    if ((raw < AUDIO_OFFSET_MIN_MS || raw > AUDIO_OFFSET_MAX_MS) && target === current) {
      this.showMessage(t('timing.calibration_limited', { suggested: raw }));
      return;
    }
    if (target === current) {
      this.showMessage(t('timing.calibration_ok'));
      return;
    }
    setTextIfChanged(
      this.controls.calibrationSuggestion,
      t('timing.calibration_ready', { suggested: target, current }),
    );
    setHidden(this.controls.calibrationSuggestion, false);
    setHidden(this.controls.applySuggestion, false);
    setHidden(this.controls.dismissSuggestion, false);
    setDisabled(this.controls.applySuggestion, false);
    setDisabled(this.controls.dismissSuggestion, false);
  }

  showMessage(text) {
    setTextIfChanged(this.controls.calibrationSuggestion, text);
    setHidden(this.controls.calibrationSuggestion, false);
  }
}

function safeStorage() {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}
