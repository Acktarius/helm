const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

test('desktop installers include the GPL and third-party notices', () => {
  const dir = 'apps/helm-desktop';
  const { bundle } = JSON.parse(fs.readFileSync(path.join(dir, 'tauri.conf.json')));
  for (const source of [
    '../../LICENSE',
    'frontend/src/icons/PHOSPHOR-LICENSE',
    'resources/THIRD-PARTY-NOTICES.txt',
  ]) {
    assert.ok(bundle.resources[source], source);
    assert.ok(fs.statSync(path.join(dir, source)).isFile());
  }
});

test('static TUI downloads include the license on tags and manual builds', () => {
  const workflow = fs.readFileSync('.github/workflows/release.yml', 'utf8');
  const tui = workflow.split('  tui-static:')[1];
  assert.ok(tui.includes('cp LICENSE "dist/$name.LICENSE.txt"'));
  const asset = 'dist/${{ steps.artifact.outputs.name }}.LICENSE.txt';
  assert.ok(tui.includes('"' + asset + '"'));
  assert.ok(tui.split('actions/upload-artifact@')[1].includes(asset));
});

test('only GPLv3-compatible library licences are accepted', async () => {
  const { isAccepted } = await import('../third-party-notices.mjs');
  for (const ok of [
    'MIT',
    'MIT/Apache-2.0',
    'GPL-2.0-only OR MIT',
    'Apache-2.0 WITH LLVM-exception',
    'ISC AND (Apache-2.0 OR LicenseRef-Closed)',
  ]) {
    assert.ok(isAccepted(ok), ok);
  }
  for (const bad of [undefined, '', 'GPL-2.0-only', 'MIT AND SSPL-1.0', 'SEE LICENSE IN file.txt', 'MIT; exit']) {
    assert.ok(!isAccepted(bad), String(bad));
  }
});
