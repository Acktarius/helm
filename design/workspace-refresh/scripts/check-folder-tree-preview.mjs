// Static design checks. Runs offline and requires only Node.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { Script } from 'node:vm';

const read = file => readFile(new URL(`../${file}`, import.meta.url), 'utf8');
const [html, css, js, walkthrough] = await Promise.all([
  read('folder-tree-preview.html'),
  read('folder-tree-preview.css'),
  read('folder-tree-preview.js'),
  read('FOLDER-TREE.md'),
]);

const frames = Array.from({ length: 9 }, (_, i) => `F0${i + 1}`);
assert.deepEqual([...html.matchAll(/<option value="(F\d\d)">/g)].map(match => match[1]), frames);
for (const frame of frames) {
  assert.match(js, new RegExp(`^  ${frame}: \\{`, 'm'), `${frame} has its own configuration`);
  assert.ok(walkthrough.includes(`folder-tree-preview.html#${frame}`), `${frame} is linked from the walkthrough`);
}

for (const source of [html, css, js]) {
  assert.doesNotMatch(source, /(?:https?:\/\/|["'=\s]\/\/[a-z\d][^/]*\.)/i, 'preview has no remote URLs');
}
assert.doesNotMatch(css, /@import|\burl\s*\(/i);
assert.doesNotMatch(js, /\b(?:fetch|XMLHttpRequest|WebSocket|EventSource|sendBeacon)\b/);
const references = [...html.matchAll(/\b(?:href|src)="([^"]+)"/g)]
  .map(match => match[1]).filter(reference => !reference.startsWith('#'));
assert.deepEqual(references, ['folder-tree-preview.css', 'folder-tree-preview.js', 'FOLDER-TREE.md']);
new Script(js, { filename: 'folder-tree-preview.js' });

assert.match(html, /role="tree"/);
assert.match(html, /role="treeitem" aria-level="1" aria-expanded="false" tabindex="-1"/);
assert.match(js, /setAttribute\('aria-expanded', expanded\)/);
assert.match(js, /setAttribute\('aria-level', level\)/);
assert.match(js, /setAttribute\('aria-current', 'location'\)/);
assert.match(js, /tabIndex = isCursor \? 0 : -1/);
assert.match(css, /\[role=treeitem\]:focus > \.tree-row/);

for (const state of ['not_loaded', 'loading', 'slow', 'stalled', 'no_subfolders', 'truncated',
  'failed', 'unavailable', 'archive', 'hidden', 'no_folder_tree']) {
  assert.ok(js.includes(`'${state}'`) || js.includes(`"${state}"`), `F05 includes ${state}`);
}
assert.match(js, /Collapse to cancel/);
assert.match(js, /2,000 more subfolders/);
assert.match(js, /Open in pane/);
assert.match(html, /role="menu"/);
assert.match(js, /role="separator"/);
assert.match(css, /:root\[data-theme=night\]/);
assert.match(css, /\[data-frame=F07\].*960px.*720px/);
assert.deepEqual(
  [...html.matchAll(/name="tree-layout" value="([^"]+)"/g)].map(match => match[1]),
  ['off', 'shared', 'per_pane'],
);
assert.match(html, /Reset to default/);

console.log('PASS: nine frames, local assets, tree accessibility markup, node states, resize and Settings.');
