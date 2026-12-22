// External resource import for the browser viewer.
//
// Mirrors the Android importer's package semantics (player SongLibrary.kt):
// - song packages are directories (or ZIP entries) that hold at least one canonical
//   `notes_*.json` chart file, plus optional song.json / audio / cover; a package without
//   song.json gets a synthesized manifest (inferManifest) checked and added like a written
//   song.json — the browser cannot write to disk, so the generated file lives in the stored
//   package files; every path must be safe (no leading '/', no backslashes, no '..' segments);
// - skin packs contribute atlas.png/atlas.json/assets-manifest.json, ui/<name>.png and
//   anim/** entries only;
// - sound packs contribute the hit/ and ui/ trees (one wrapping directory tolerated).
// Everything stays in the browser: entries become Blobs, persistence lives in
// import-store.mjs, and catalogs consume the classified result.

import { errorDescriptor, localizedError } from './i18n.mjs';

function importError(key, params = {}) {
  return { i18nKey: key, i18nParams: params };
}

const MAX_ZIP_ENTRIES = 20000;
const MAX_ZIP_BYTES = 1024 * 1024 * 1024;

// Canonical chart file per difficulty key (the same table as Android SongLibrary.kt).
export const CHART_FILES = {
  b: 'notes_basic.json',
  m: 'notes_medium.json',
  h: 'notes_hard.json',
  s: 'notes_special.json',
  w: 'notes_white_hard.json',
};
// Audio containers the native decoder reads (Ogg Vorbis, PCM WAV); image formats covers accept.
const AUDIO_EXTS = new Set(['ogg', 'wav', 'm4a']);
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'webp']);

function fileExtension(name) {
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
}

// Manifest synthesized for a package directory that carries no song.json: id/title are the
// directory label, charts maps every canonical notes_*.json present, audio/cover pick the first
// file with a decodable extension (a file named audio.* / cover.* wins over the rest, which
// sort by name). Null when the directory holds no chart file — it is not a package.
export function inferManifest(label, filesByName) {
  const charts = {};
  for (const [diff, fileName] of Object.entries(CHART_FILES)) {
    if (filesByName.has(fileName)) charts[diff] = fileName;
  }
  if (Object.keys(charts).length === 0) return null;
  const names = [...filesByName.keys()].sort((a, b) => a.localeCompare(b, 'en', { sensitivity: 'base' }));
  const pick = (stem, exts) => {
    const candidates = names.filter((name) => exts.has(fileExtension(name)));
    const exact = candidates.find((name) => name.slice(0, name.lastIndexOf('.')).toLowerCase() === stem);
    return exact ?? candidates[0] ?? null;
  };
  const manifest = { format: 1, id: label, title: label, artist: '', version: 0, charts };
  const audio = pick('audio', AUDIO_EXTS);
  if (audio) manifest.audio = audio;
  const cover = pick('cover', IMAGE_EXTS);
  if (cover) manifest.cover = cover;
  return manifest;
}

export function isUnsafePath(name) {
  return (
    name.startsWith('/') ||
    name.includes('\\') ||
    name.split('/').some((segment) => segment === '..')
  );
}

function sanitizeName(name) {
  const cleaned = name.replace(/[/\\\u0000-\u001f]/g, '_').trim();
  return cleaned || 'imported';
}

// Same acceptance rules as the Android skin importer, minus the platform file handling.
export function skinRelativePath(name) {
  if (name.includes('\\') || name.startsWith('/')) return null;
  const parts = name.split('/').filter((part) => part.length > 0);
  if (parts.length === 0 || parts.some((part) => part === '..' || part === '.')) return null;
  const file = parts[parts.length - 1];
  const parent = parts[parts.length - 2];
  const anim = parts.lastIndexOf('anim');
  if (anim >= 0) {
    const tail = parts.slice(anim);
    const accepted = tail.length === 2
      ? file.endsWith('.anim.json')
      : tail.length === 4 && tail[1] === 'textures' && file.endsWith('.png');
    return accepted ? tail.join('/') : null;
  }
  if (file === 'atlas.png' || file === 'atlas.json' || file === 'assets-manifest.json') return file;
  if (parent === 'ui' && file.endsWith('.png')) return `ui/${file}`;
  return null;
}

// Same tail normalization as the Android sound-pack importer.
export function sfxRelativePath(name) {
  const normalized = name.replaceAll('\\', '/').replace(/^\/+/, '');
  if (normalized.split('/').includes('..')) return null;
  let tail = null;
  if (normalized.startsWith('hit/') || normalized.startsWith('ui/')) tail = normalized;
  else if (normalized.includes('/hit/')) tail = `hit/${normalized.split('/hit/').pop()}`;
  else if (normalized.includes('/ui/')) tail = `ui/${normalized.split('/ui/').pop()}`;
  if (tail === null || tail.endsWith('/') || tail.includes('..')) return null;
  return tail;
}

async function streamToBlob(stream, type = '') {
  const reader = stream.getReader();
  const chunks = [];
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
  }
  return new Blob(chunks, { type });
}

function findEndOfCentralDirectory(view, bytes) {
  const min = Math.max(0, bytes.byteLength - 65557);
  for (let i = bytes.byteLength - 22; i >= min; i -= 1) {
    if (view.getUint32(i, true) === 0x06054b50) return i;
  }
  throw localizedError('import_error.not_zip');
}

function zip64Value(extra, wanted) {
  // Extra fields: sequence of (id u16, size u16, data). ZIP64 (0x0001) stores, in order,
  // whichever of uncompressed size / compressed size / local offset / disk are.
  let offset = 0;
  while (offset + 4 <= extra.byteLength) {
    const id = extra.getUint16(offset, true);
    const size = extra.getUint16(offset + 2, true);
    if (id === 0x0001) {
      let cursor = offset + 4;
      const values = [];
      while (cursor + 8 <= offset + 4 + size) {
        values.push(Number(extra.getBigUint64(cursor, true)));
        cursor += 8;
      }
      return values[wanted] ?? null;
    }
    offset += 4 + size;
  }
  return null;
}

// Minimal ZIP reader: central-directory driven, stored + deflate entries.
export async function parseZip(blob) {
  const buffer = await blob.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  const view = new DataView(buffer);
  const eocd = findEndOfCentralDirectory(view, bytes);
  const count = view.getUint16(eocd + 10, true);
  let cdSize = view.getUint32(eocd + 12, true);
  let cdOffset = view.getUint32(eocd + 16, true);
  if (count >= 0xffff || cdSize === 0xffffffff || cdOffset === 0xffffffff) {
    // ZIP64 end of central directory locator sits just before the EOCD.
    const locator = eocd - 20;
    if (locator < 0 || view.getUint32(locator, true) !== 0x07064b50) {
      throw localizedError('import_error.zip64_locator');
    }
    const zip64Eocd = Number(view.getBigUint64(locator + 8, true));
    cdSize = Number(view.getBigUint64(zip64Eocd + 32, true));
    cdOffset = Number(view.getBigUint64(zip64Eocd + 48, true));
  }
  if (count > MAX_ZIP_ENTRIES) throw localizedError('import_error.too_many_entries', { count });

  const entries = [];
  let total = 0;
  let cursor = cdOffset;
  const decoder = new TextDecoder();
  for (let n = 0; n < count; n += 1) {
    if (view.getUint32(cursor, true) !== 0x02014b50) throw localizedError('import_error.corrupt_central_directory');
    const method = view.getUint16(cursor + 10, true);
    let compressed = view.getUint32(cursor + 20, true);
    let uncompressed = view.getUint32(cursor + 24, true);
    const nameLen = view.getUint16(cursor + 28, true);
    const extraLen = view.getUint16(cursor + 30, true);
    const commentLen = view.getUint16(cursor + 32, true);
    let localOffset = view.getUint32(cursor + 42, true);
    const nameBytes = bytes.subarray(cursor + 46, cursor + 46 + nameLen);
    const name = decoder.decode(nameBytes);
    const extra = new DataView(buffer, cursor + 46 + nameLen, extraLen);
    const which = [];
    if (uncompressed === 0xffffffff) which.push(0);
    if (compressed === 0xffffffff) which.push(1);
    if (localOffset === 0xffffffff) which.push(2);
    if (which.length > 0) {
      for (const index of which) {
        const value = zip64Value(extra, index);
        if (value === null) throw localizedError('import_error.corrupt_zip64_extra');
        if (index === 0) uncompressed = value;
        else if (index === 1) compressed = value;
        else localOffset = value;
      }
    }
    cursor += 46 + nameLen + extraLen + commentLen;
    if (name.endsWith('/')) continue;
    total += uncompressed;
    if (total > MAX_ZIP_BYTES) throw localizedError('import_error.size_limit');
    if (view.getUint32(localOffset, true) !== 0x04034b50) {
      throw localizedError('import_error.corrupt_local_header', { name });
    }
    const localNameLen = view.getUint16(localOffset + 26, true);
    const localExtraLen = view.getUint16(localOffset + 28, true);
    const dataStart = localOffset + 30 + localNameLen + localExtraLen;
    const data = bytes.subarray(dataStart, dataStart + compressed);
    let fileBlob;
    if (method === 0) {
      fileBlob = new Blob([data.slice()]);
    } else if (method === 8) {
      if (typeof DecompressionStream === 'undefined') {
        throw localizedError('import_error.deflate_unsupported');
      }
      const stream = new Blob([data.slice()]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
      fileBlob = await streamToBlob(stream);
    } else {
      throw localizedError('import_error.unsupported_compression', { method, name });
    }
    if (fileBlob.size !== uncompressed) {
      throw localizedError('import_error.size_mismatch', {
        name,
        actual: fileBlob.size,
        expected: uncompressed,
      });
    }
    entries.push({ path: name, blob: fileBlob });
  }
  return entries;
}

function isZipFile(file) {
  return /\.zip$/i.test(file.name ?? '') || file.type === 'application/zip' || file.type === 'application/x-zip-compressed';
}

export function entriesFromFiles(files) {
  return [...(files ?? [])].map((file) => ({ path: file.webkitRelativePath || file.name, blob: file }));
}

async function walkEntry(entry, prefix, out) {
  if (entry.isFile) {
    const file = await new Promise((resolve, reject) => entry.file(resolve, reject));
    out.push({ path: prefix + entry.name, blob: file });
    return;
  }
  if (!entry.isDirectory) return;
  const reader = entry.createReader();
  for (;;) {
    const children = await new Promise((resolve, reject) => reader.readEntries(resolve, reject));
    if (children.length === 0) break;
    for (const child of children) await walkEntry(child, `${prefix + entry.name}/`, out);
  }
}

export async function entriesFromDrop(dataTransfer) {
  const items = [...(dataTransfer?.items ?? [])];
  const entries = items.filter((item) => typeof item.webkitGetAsEntry === 'function');
  if (entries.length > 0) {
    const out = [];
    for (const item of entries) {
      const entry = item.webkitGetAsEntry();
      if (entry) await walkEntry(entry, '', out);
    }
    if (out.length > 0) return out;
  }
  return entriesFromFiles(dataTransfer?.files ?? []);
}

async function packageFromManifest(root, manifest, filesByName, errors) {
  const label = root === '' ? 'imported' : sanitizeName(root.split('/').pop());
  const labelParam = label === 'imported' ? importError('import.root_fallback') : label;
  const charts = manifest?.charts;
  if (!manifest || typeof manifest !== 'object' || !charts || typeof charts !== 'object' || Object.keys(charts).length === 0) {
    errors.push(importError('import_error.missing_charts', { label: labelParam }));
    return null;
  }
  for (const [diff, fileName] of Object.entries(charts)) {
    if (typeof fileName !== 'string' || fileName.includes('/') || fileName.includes('..') || !filesByName.has(fileName)) {
      errors.push(importError('import_error.chart_missing', { label: labelParam, diff, file: fileName }));
      return null;
    }
  }
  const clean = { ...manifest };
  for (const field of ['audio', 'cover']) {
    const value = clean[field];
    if (typeof value === 'string' && (value.includes('/') || value.includes('..') || !filesByName.has(value))) {
      delete clean[field];
    }
  }
  const id = typeof clean.id === 'string' && clean.id.trim() !== '' ? clean.id : label;
  return {
    key: `${id}|${label}`,
    manifest: clean,
    files: filesByName,
  };
}

// Classify loose files / folder trees / ZIP contents into packages, skin and sfx.
export async function classifyEntries(entries) {
  const errors = [];
  const usable = [];
  for (const entry of entries ?? []) {
    if (!entry?.path || !entry.blob) continue;
    if (isUnsafePath(entry.path)) {
      errors.push(importError('import_error.unsafe_path', { path: entry.path }));
      continue;
    }
    usable.push(entry);
  }

  const roots = new Map(); // root -> Map(fileName -> blob)
  const skin = new Map();
  const sfx = new Map();
  for (const entry of usable) {
    const rel = skinRelativePath(entry.path);
    if (rel) skin.set(rel, entry.blob);
    const sfxRel = sfxRelativePath(entry.path);
    if (sfxRel) sfx.set(sfxRel, entry.blob);
    const slash = entry.path.lastIndexOf('/');
    const fileName = slash >= 0 ? entry.path.slice(slash + 1) : entry.path;
    const root = slash >= 0 ? entry.path.slice(0, slash) : '';
    const bucket = roots.get(root) ?? new Map();
    bucket.set(fileName, entry.blob);
    roots.set(root, bucket);
  }

  const packages = [];
  for (const [root, filesByName] of roots) {
    const manifestBlob = filesByName.get('song.json');
    if (!manifestBlob) {
      // No song.json: a directory holding canonical chart files is still a package; its
      // manifest is synthesized here and the generated song.json joins the package files.
      const label = root === '' ? 'imported' : sanitizeName(root.split('/').pop());
      const manifest = inferManifest(label, filesByName);
      if (!manifest) continue;
      const pkg = await packageFromManifest(root, manifest, filesByName, errors);
      if (pkg) {
        pkg.files.set('song.json', new Blob([JSON.stringify(pkg.manifest, null, 2) + '\n'], { type: 'application/json' }));
        packages.push(pkg);
      }
      continue;
    }
    let manifest;
    try {
      manifest = JSON.parse(await manifestBlob.text());
    } catch {
      errors.push(importError('import_error.invalid_manifest', { root: root || importError('import.root_fallback') }));
      continue;
    }
    const pkg = await packageFromManifest(root, manifest, filesByName, errors);
    if (pkg) packages.push(pkg);
  }
  return { packages, skin, sfx, errors };
}

export async function importFromFiles(files) {
  const entries = [];
  const errors = [];
  for (const file of files ?? []) {
    if (isZipFile(file)) {
      try {
        entries.push(...(await parseZip(file)));
      } catch (error) {
        errors.push(importError('import_error.zip_file', { file: file.name, reason: errorDescriptor(error) }));
      }
    } else {
      entries.push({ path: file.webkitRelativePath || file.name, blob: file });
    }
  }
  const classified = await classifyEntries(entries);
  return { ...classified, errors: [...errors, ...classified.errors] };
}
