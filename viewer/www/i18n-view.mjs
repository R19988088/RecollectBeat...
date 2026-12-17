// Localization adapter for the viewer pages.
//
// The pure dictionary and locale resolution live in i18n.mjs. This module owns persistence,
// <html lang>, data-i18n/data-i18n-attr bindings and the language selector change event.

import { getLocale, normalizePreference, resolveLocale, setLocale, STORAGE_KEY, SYSTEM, t } from './i18n.mjs';

function defaultStorage() {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

function browserLanguages(navigatorRef) {
  const languages = navigatorRef?.languages;
  if (languages && typeof languages.length === 'number' && languages.length > 0) return languages;
  return navigatorRef?.language ? [navigatorRef.language] : [];
}

function parseAttrBindings(spec) {
  const bindings = [];
  for (const part of String(spec ?? '').split(';')) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    const separator = trimmed.indexOf(':');
    if (separator <= 0) continue;
    const attribute = trimmed.slice(0, separator).trim();
    const key = trimmed.slice(separator + 1).trim();
    if (attribute && key) bindings.push([attribute, key]);
  }
  return bindings;
}

export class I18nView {
  constructor({
    select = null,
    onChange = () => {},
    documentRef = globalThis.document,
    storage,
    navigatorRef = globalThis.navigator,
  } = {}) {
    this.select = select;
    this.onChange = onChange;
    this.document = documentRef;
    this.storage = storage === undefined ? defaultStorage() : storage;
    this.navigator = navigatorRef;
    this._preference = SYSTEM;
    this.selectBound = false;
  }

  start() {
    this._preference = normalizePreference(this.readStoredPreference());
    this.applyLocale();
    if (this.select && !this.selectBound) {
      this.selectBound = true;
      this.select.addEventListener('change', () => this.setPreference(this.select.value));
    }
    this.applyStatic();
  }

  setPreference(value) {
    this._preference = normalizePreference(value);
    this.writeStoredPreference(this._preference);
    const locale = this.applyLocale();
    this.applyStatic();
    this.onChange?.({ locale, preference: this.preference });
  }

  applyLocale() {
    const locale = resolveLocale(this.preference, browserLanguages(this.navigator));
    setLocale(locale);
    return locale;
  }

  readStoredPreference() {
    if (!this.storage) return SYSTEM;
    try {
      return this.storage.getItem(STORAGE_KEY);
    } catch {
      return SYSTEM;
    }
  }

  writeStoredPreference(value) {
    if (!this.storage) return;
    try {
      this.storage.setItem(STORAGE_KEY, value);
    } catch {
      // Storage can be unavailable in private or sandboxed contexts; the in-memory choice still applies.
    }
  }

  applyStatic() {
    const root = this.document;
    if (!root) return;
    root.documentElement.lang = getLocale();
    for (const element of root.querySelectorAll('[data-i18n]')) {
      const key = element.getAttribute('data-i18n');
      if (key) element.textContent = t(key);
    }
    for (const element of root.querySelectorAll('[data-i18n-attr]')) {
      for (const [attribute, key] of parseAttrBindings(element.getAttribute('data-i18n-attr'))) {
        element.setAttribute(attribute, t(key));
      }
    }
    if (this.select) this.select.value = this.preference;
  }

  get locale() {
    return getLocale();
  }

  get preference() {
    return this._preference;
  }
}
