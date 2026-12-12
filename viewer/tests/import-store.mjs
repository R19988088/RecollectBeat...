import assert from 'node:assert/strict';
import { ImportStore } from '../www/import-store.mjs';

const store = new ImportStore({ indexedDBRef: null });
assert.deepEqual([...(await store.load()).packages], []);

const pkg = {
  key: 'test|Test Pack',
  manifest: { id: 'test', title: 'Test' },
  files: new Map([['song.json', new Blob(['{}'])], ['notes_hard.json', new Blob(['{"notes":[]}'])]]),
};
await store.save({
  packages: [pkg],
  skin: new Map([['atlas.png', new Blob(['atlas'])]]),
  sfx: new Map([['hit/default1/just.ogg', new Blob(['hit'])]]),
});

const loaded = await store.load();
assert.equal(loaded.packages.length, 1);
assert.equal(loaded.packages[0].key, 'test|Test Pack');
assert.equal(loaded.packages[0].manifest.title, 'Test');
assert.equal(loaded.packages[0].files.get('notes_hard.json') instanceof Blob, true);
assert.equal(loaded.skin.get('atlas.png') instanceof Blob, true);
assert.equal(loaded.sfx.get('hit/default1/just.ogg') instanceof Blob, true);

await store.clear();
const cleared = await store.load();
assert.equal(cleared.packages.length, 0);
assert.equal(cleared.skin.size, 0);
assert.equal(cleared.sfx.size, 0);

console.log('viewer import-store tests passed');
