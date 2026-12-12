// Persistence for browser-imported resources (packages, skin, sound effects).
//
// Primary backend is IndexedDB (packaged Blobs survive reloads, like the Android
// player's private library directory). Where IndexedDB is unavailable (private
// browsing, tests) an in-memory mirror keeps the same session working and load()
// simply returns what this session imported. All failures are non-fatal: the page
// keeps working with whatever could be stored.

const DB_NAME = 'recollectbeat-imports';
const DB_VERSION = 1;
const STORES = ['packages', 'skin', 'sfx'];

function requestToPromise(request) {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
}

function transactionToPromise(transaction) {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () => reject(transaction.error);
    transaction.onabort = () => reject(transaction.error);
  });
}

export class ImportStore {
  constructor({ indexedDBRef = globalThis.indexedDB } = {}) {
    this.indexedDB = indexedDBRef ?? null;
    this.memory = { packages: new Map(), skin: new Map(), sfx: new Map() };
    this.dbPromise = null;
  }

  memorySnapshot() {
    return {
      packages: [...this.memory.packages.values()].map((pkg) => ({
        key: pkg.key,
        manifest: pkg.manifest,
        files: new Map(pkg.files),
      })),
      skin: new Map(this.memory.skin),
      sfx: new Map(this.memory.sfx),
    };
  }

  open() {
    if (!this.indexedDB) return Promise.resolve(null);
    this.dbPromise ??= new Promise((resolve) => {
      const request = this.indexedDB.open(DB_NAME, DB_VERSION);
      request.onupgradeneeded = () => {
        const db = request.result;
        if (!db.objectStoreNames.contains('packages')) db.createObjectStore('packages', { keyPath: 'key' });
        if (!db.objectStoreNames.contains('skin')) db.createObjectStore('skin', { keyPath: 'path' });
        if (!db.objectStoreNames.contains('sfx')) db.createObjectStore('sfx', { keyPath: 'path' });
      };
      request.onsuccess = () => resolve(request.result);
      request.onerror = () => resolve(null);
    });
    return this.dbPromise;
  }

  async storeValues(name) {
    const db = await this.open();
    if (!db) return null;
    const tx = db.transaction(name, 'readonly');
    return requestToPromise(tx.objectStore(name).getAll());
  }

  async putValues(name, values) {
    const db = await this.open();
    if (!db || values.length === 0) return;
    const tx = db.transaction(name, 'readwrite');
    const store = tx.objectStore(name);
    for (const value of values) store.put(value);
    await transactionToPromise(tx);
  }

  async clearStore(name) {
    const db = await this.open();
    if (!db) return;
    const tx = db.transaction(name, 'readwrite');
    tx.objectStore(name).clear();
    await transactionToPromise(tx);
  }

  // Returns { packages: [{key, manifest, files: Map}], skin: Map, sfx: Map }.
  async load() {
    try {
      const [packages, skin, sfx] = await Promise.all(STORES.map((name) => this.storeValues(name)));
      if (packages === null || skin === null || sfx === null) return this.memorySnapshot();
      this.memory.packages = new Map(packages.map((pkg) => [pkg.key, {
        key: pkg.key,
        manifest: pkg.manifest,
        files: new Map(pkg.files),
      }]));
      this.memory.skin = new Map(skin.map((row) => [row.path, row.blob]));
      this.memory.sfx = new Map(sfx.map((row) => [row.path, row.blob]));
      return this.memorySnapshot();
    } catch {
      return this.memorySnapshot();
    }
  }

  async save(result) {
    for (const pkg of result.packages ?? []) {
      this.memory.packages.set(pkg.key, pkg);
    }
    for (const [rel, blob] of result.skin ?? []) this.memory.skin.set(rel, blob);
    for (const [rel, blob] of result.sfx ?? []) this.memory.sfx.set(rel, blob);
    try {
      await this.putValues('packages', (result.packages ?? []).map((pkg) => ({
        key: pkg.key,
        manifest: pkg.manifest,
        files: [...pkg.files.entries()],
      })));
      await this.putValues('skin', [...(result.skin ?? [])].map(([path, blob]) => ({ path, blob })));
      await this.putValues('sfx', [...(result.sfx ?? [])].map(([path, blob]) => ({ path, blob })));
    } catch {
      // In-memory copy already updated; persistence is best-effort.
    }
  }

  async clear() {
    this.memory = { packages: new Map(), skin: new Map(), sfx: new Map() };
    try {
      await Promise.all(STORES.map((name) => this.clearStore(name)));
    } catch {
      // Memory is already cleared for this session.
    }
  }
}
