// DOM view for the song library panel.
//
// This module owns filter controls, card list rendering and row interaction. Loading a chart or
// changing playback state remains in the page and is exposed through the two callbacks below.

import { t } from './i18n.mjs';

const DEFAULT_FILTERS = Object.freeze({ query: '', tag: '', diff: '', sort: 'title' });

export function normalizeFilters(filters = {}) {
  return {
    query: String(filters.query ?? ''),
    tag: String(filters.tag ?? ''),
    diff: String(filters.diff ?? ''),
    sort: String(filters.sort ?? DEFAULT_FILTERS.sort),
  };
}

export class LibraryView {
  constructor({
    catalog,
    cardView,
    columns,
    list,
    empty,
    count,
    controls,
    summary = {},
    getBrowse,
    getSelection,
    onMarkSelection,
    onSelect,
    onDecide,
    documentRef = globalThis.document,
    requestFrame = globalThis.requestAnimationFrame,
  }) {
    this.catalog = catalog;
    this.cardView = cardView;
    this.columns = columns;
    this.list = list;
    this.empty = empty;
    this.count = count;
    this.controls = controls;
    this.summary = summary;
    this.getBrowse = getBrowse;
    this.getSelection = getSelection;
    this.onMarkSelection = onMarkSelection;
    this.onSelect = onSelect;
    this.onDecide = onDecide;
    this.document = documentRef;
    this.requestFrame = requestFrame
      ? requestFrame.bind(globalThis)
      : (callback) => setTimeout(callback, 0);
    this.filters = normalizeFilters();
    this.renderQueued = false;
  }

  bind() {
    this.controls.search.addEventListener('input', () => {
      this.filters.query = this.controls.search.value;
      this.scheduleRender();
    });
    this.controls.tag.addEventListener('change', () => {
      this.filters.tag = this.controls.tag.value;
      this.scheduleRender();
    });
    this.controls.diff.addEventListener('change', () => {
      this.filters.diff = this.controls.diff.value;
      this.scheduleRender();
    });
    this.controls.sort.addEventListener('change', () => {
      this.filters.sort = this.controls.sort.value;
      this.scheduleRender();
    });
    this.controls.reset.addEventListener('click', () => {
      this.resetFilters();
    });

    this.list.addEventListener('click', (event) => {
      const song = this.songFromEvent(event);
      if (song) this.onSelect(song);
    });
    this.list.addEventListener('dblclick', (event) => {
      const song = this.songFromEvent(event);
      if (!song) return;
      if (this.getBrowse()?.id !== song.id) this.onSelect(song);
      this.onDecide();
    });
    this.list.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' && event.key !== ' ') return;
      const song = this.songFromEvent(event);
      if (!song) return;
      event.preventDefault();
      if (event.key === 'Enter' && this.getBrowse()?.id === song.id) this.onDecide();
      else this.onSelect(song);
    });
  }

  setFilters(filters, { render = false } = {}) {
    this.filters = normalizeFilters({ ...this.filters, ...filters });
    this.controls.search.value = this.filters.query;
    this.controls.tag.value = this.filters.tag;
    this.controls.diff.value = this.filters.diff;
    this.controls.sort.value = this.filters.sort;
    if (render) this.render();
  }

  resetFilters() {
    this.setFilters(DEFAULT_FILTERS);
    this.scheduleRender();
  }

  filteredCount() {
    return this.catalog.filtered(this.filters).length;
  }

  showLoading() {
    if (this.count) this.count.textContent = t('library.count_loading');
  }

  // The tag filter offers whatever tags the loaded library actually carries
  // (the unified replacement for the old per-generation version list).
  syncTagOptions() {
    const select = this.controls.tag;
    if (!select) return;
    const counts = new Map();
    for (const song of this.catalog.songs ?? []) {
      for (const tag of song.tags ?? []) counts.set(tag, (counts.get(tag) ?? 0) + 1);
    }
    const esc = (text) => String(text)
      .replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
    const sorted = [...counts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
    const current = select.value;
    select.innerHTML = `<option value="">${esc(t('filters.tag_all'))}</option>` + sorted
      .map(([tag, count]) => `<option value="${esc(tag)}">${esc(t('filters.tag_option', { name: tag, count }))}</option>`)
      .join('');
    select.value = counts.has(current) ? current : '';
    this.filters.tag = select.value;
  }

  updateCatalogSummary(loaded) {
    this.syncTagOptions();
    if (!this.summary.source || !this.summary.stats) return;
    if (loaded.source === 'arcade') {
      this.summary.source.textContent = loaded.data.data_version || t('library.source_default');
      this.summary.stats.textContent = t('library.summary_stats', {
        songs: this.catalog.songs.length,
        charts: this.catalog.chartCount(),
        covers: this.catalog.jacketCount(),
        audio: this.catalog.audioCount(),
        type4: this.catalog.type4ChartCount(),
      });
    } else if (loaded.source === 'files') {
      this.summary.source.textContent = t('library.source_files');
      this.summary.stats.textContent = t('library.summary_files', { count: this.catalog.songs.length });
    } else {
      // Static hosting: the file picker and drag/drop remain the entry points.
      this.summary.source.textContent = '';
      this.summary.stats.textContent = t('library.empty_library');
    }
  }

  render() {
    this.columns?.cancel();
    const songs = this.catalog.filtered(this.filters);
    const fragment = this.document.createDocumentFragment();
    for (const song of songs) {
      fragment.appendChild(this.cardView.create(song, this.getBrowse(), this.getSelection()));
    }
    this.list.replaceChildren(fragment);
    this.empty.classList.toggle('hidden', songs.length > 0);
    const filtered = this.filters.query || this.filters.tag || this.filters.diff;
    this.count.textContent = filtered
      ? t('library.count_filtered', { shown: songs.length, count: this.catalog.songs.length, total: this.catalog.songs.length })
      : t('library.count', { count: this.catalog.songs.length });
    this.markSelection();
    this.requestFrame(() => {
      for (const row of this.list.children) {
        this.squeezeText(row.querySelector('.song-title'));
        this.squeezeText(row.querySelector('.song-artist'));
      }
    });
  }

  scheduleRender() {
    if (this.renderQueued) return;
    this.renderQueued = true;
    this.requestFrame(() => {
      this.renderQueued = false;
      this.render();
    });
  }

  syncSelection(songId) {
    this.markSelection();
    this.refresh(songId);
  }

  refresh(songId) {
    const song = this.catalog.findSong(songId);
    const row = this.rowFor(songId);
    if (song && row) this.cardView.update(row, song, this.getBrowse(), this.getSelection());
  }

  reveal(songId) {
    const row = this.rowFor(songId);
    if (row) this.columns.reveal(row);
  }

  markSelection() {
    const selected = this.getBrowse();
    let active = null;
    for (const row of this.list.children) {
      const matches = Boolean(selected && row.dataset.song === selected.id);
      row.classList.toggle('active', matches);
      if (matches) active = row;
    }
    this.onMarkSelection?.(active);
  }

  songFromEvent(event) {
    const row = event.target.closest('.song');
    if (!row) return null;
    return this.catalog.findSong(row.dataset.song);
  }

  rowFor(songId) {
    const escaped = this.document.defaultView?.CSS?.escape
      ? this.document.defaultView.CSS.escape(songId)
      : String(songId).replace(/["\\]/g, '\\$&');
    return this.list.querySelector(`.song[data-song="${escaped}"]`);
  }

  squeezeText(element) {
    if (!element) return;
    element.style.transform = '';
    const overflow = element.scrollWidth - element.clientWidth;
    if (overflow <= 0) return;
    const ratio = Math.max(0.55, element.clientWidth / element.scrollWidth);
    element.style.transform = `scaleX(${ratio.toFixed(3)})`;
  }
}
