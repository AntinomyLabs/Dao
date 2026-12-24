import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { cargoMetadata, cratePackages, fontFamilies, header, licenseFiles, npmPackages, readText, shippedCrates } from './licenses-packages.js';
import { choices, collect } from './licenses-texts.js';
import { unlisted } from './licenses.js';

const APACHE = 'Apache License, the canonical text';

const pkg = (name, license, files = {}, more = {}) => ({
  name,
  version: '1.0.0',
  license,
  url: null,
  authors: [],
  files: Object.entries(files).map(([path, text]) => ({ path, text })),
  ...more,
});

/** The texts one package gets, among others. */
function textsOf(one, ...others) {
  const { components, texts } = collect([one, ...others], APACHE);
  return components.find((c) => c.name === one.name).texts.map((i) => texts[i]);
}

test('a licence expression offers a choice, or asks for all', () => {
  assert.deepEqual(choices('MIT'), ['MIT']);
  assert.deepEqual(choices('MIT/Apache-2.0'), ['MIT', 'Apache-2.0']);
  assert.deepEqual(choices('Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT'), ['Apache-2.0 WITH LLVM-exception', 'Apache-2.0', 'MIT']);
  assert.equal(choices('(MIT OR Apache-2.0) AND Unicode-3.0'), null);
});

test('Apache-2.0 is taken where it is offered, with the notices', () => {
  const files = { 'LICENSE-APACHE': 'their copy', 'LICENSE-MIT': 'mit' };
  assert.deepEqual(textsOf(pkg('a', 'MIT OR Apache-2.0', files)), [APACHE]);
  assert.deepEqual(textsOf(pkg('a', 'Apache-2.0 / MIT', files)), [APACHE]);
  const notices = { NOTICE: 'notice', 'LICENSE-THIRD-PARTY': 'third', 'src/spin/LICENSE': 'spin' };
  assert.deepEqual(textsOf(pkg('a', 'MIT OR Apache-2.0', { ...files, ...notices })), [APACHE, 'notice', 'third', 'spin']);
});

test('otherwise a package comes with its own files, all of them', () => {
  assert.deepEqual(textsOf(pkg('a', 'MIT', { LICENSE: 'mit' })), ['mit']);
  assert.deepEqual(textsOf(pkg('a', 'Apache-2.0', { LICENSE: 'their copy' })), ['their copy']);
  const both = { 'LICENSE-APACHE': 'their copy', 'LICENSE-MIT': 'mit', 'LICENSE-UNICODE': 'unicode' };
  assert.deepEqual(textsOf(pkg('a', '(MIT OR Apache-2.0) AND Unicode-3.0', both)), ['their copy', 'mit', 'unicode']);
  // An exception makes it another licence.
  assert.deepEqual(textsOf(pkg('a', 'Apache-2.0 WITH LLVM-exception OR MIT', { LICENSE: 'llvm' })), ['llvm']);
});

test('equal texts are kept once, whatever their line breaks; other holders stay apart', () => {
  const { components, texts } = collect(
    [
      pkg('b', 'MIT', { LICENSE: 'Copyright A\n\n  free to use' }),
      pkg('a', 'MIT', { LICENSE: 'Copyright A\nfree to use' }),
      pkg('C', 'MIT', { LICENSE: 'Copyright B\nfree to use' }),
    ],
    APACHE,
  );
  assert.deepEqual(components.map((c) => c.name), ['a', 'b', 'C']);
  assert.deepEqual(components.map((c) => c.texts), [[0], [0], [1]]);
  assert.equal(texts.length, 2);
});

test('without a licence file, the text comes from a package it can be told from', () => {
  const near = { url: 'https://example.org/one' };
  const twin = pkg('twin', 'BSD-3-Clause', { LICENSE: 'Copyright of the repository' }, near);
  const lost = pkg('lost', 'BSD-3-Clause', {}, { ...near, authors: ['Ann'] });
  assert.deepEqual(textsOf(lost, twin), ['Copyright of the repository']);
  assert.match(textsOf(lost, { ...twin, url: 'https://example.org/two' })[0], /^Copyright \(c\) Ann\n/);

  const mpl = pkg('mpl', 'MPL-2.0', { LICENSE: 'the MPL' });
  assert.deepEqual(textsOf(pkg('lost', 'MPL-2.0'), mpl), ['the MPL']);
});

test('without a licence file, the standard wording names the authors', () => {
  const lost = pkg('lost', 'MIT', {}, { authors: ['Ann <ann@example.org>', 'Bo'] });
  const [text] = textsOf(lost);
  assert.match(text, /^Copyright \(c\) Ann\nCopyright \(c\) Bo\n\nPermission is hereby granted/);
  assert.deepEqual(textsOf(pkg('lost', 'Apache-2.0')), [APACHE]);
  assert.deepEqual(collect([lost, pkg('fine', 'MIT', { LICENSE: 'mit' })], APACHE).rebuilt, ['lost 1.0.0']);
});

test('a package left without a text is an error that names it', () => {
  const fails = (one) => assert.throws(() => collect([pkg('fine', 'MIT', { LICENSE: 'mit' }), one], APACHE), /lost 1\.0\.0/);
  fails(pkg('lost', 'MIT'));
  fails(pkg('lost', 'MPL-2.0'));
  fails(pkg('lost', 'MIT AND ISC', {}, { authors: ['Ann'] }));
  fails(pkg('lost', null, { LICENSE: 'something' }));
  // A notice alone is no licence.
  fails(pkg('lost', 'MIT', { NOTICE: 'notice' }));
});

test('only crates that are linked into the app count', () => {
  const crate = (id, kind = 'lib') => ({ id, name: id, targets: [{ kind: [kind] }], features: { on: [], off: [] } });
  const to = (pkg, ...kinds) => ({ pkg, dep_kinds: kinds.map((kind) => ({ kind, target: null })) });
  const metadata = {
    workspace_members: ['app', 'ours'],
    packages: ['app', 'ours', 'used', 'deep', 'built', 'tested', 'inMacro', 'both'].map((id) => crate(id)).concat(crate('macro', 'proc-macro')),
    resolve: {
      nodes: [
        { id: 'app', features: [], deps: [to('ours', null), to('built', 'build'), to('macro', null), to('both', 'build', null)] },
        { id: 'ours', features: [], deps: [to('used', null), to('tested', 'dev')] },
        { id: 'used', features: ['on'], deps: [to('deep', null)] },
        { id: 'macro', features: [], deps: [to('inMacro', null)] },
        ...['deep', 'built', 'tested', 'inMacro', 'both'].map((id) => ({ id, features: [], deps: [] })),
      ],
    },
  };
  const shipped = shippedCrates(metadata);
  assert.deepEqual(shipped.map((c) => c.name).sort(), ['both', 'deep', 'used']);
  assert.deepEqual(shipped.find((c) => c.name === 'used').features, ['on']);
});

test('licence files are found by name, also in folders that are built in', (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'licenses-'));
  t.after(() => rmSync(dir, { recursive: true }));
  const yes = ['COPYING', 'LICENSE-APACHE-2.0', 'NOTICES.md', 'THIRD_PARTY', 'UNLICENSE', 'license-mit', 'ggml/LICENSE.txt'];
  const no = ['README.md', 'src/copying.rs', 'icons/copyright.mjs.map', 'tests/LICENSE', 'node_modules/x/LICENSE', 'vendor/COPYING'];
  for (const path of [...yes, ...no]) {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), `\r\n${path}\r\n`);
  }
  const files = licenseFiles(dir, ['vendor/']);
  assert.deepEqual(files.map((f) => f.path).sort(), yes.sort());
  assert.ok(files.every((f) => f.text === f.path));
});

test("the system's libdbus is not ours to license, a built-in copy is", (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'licenses-'));
  t.after(() => rmSync(dir, { recursive: true }));
  mkdirSync(join(dir, 'vendor'));
  writeFileSync(join(dir, 'vendor/COPYING'), 'GPL');
  const files = (features) => {
    const crate = { name: 'libdbus-sys', version: '1.0.0', license: 'MIT', repository: null, homepage: null, authors: [], features };
    return cratePackages({ ...crate, manifest_path: join(dir, 'Cargo.toml') })[0].files.length;
  };
  assert.equal(files([]), 0);
  assert.equal(files(['vendored']), 1);
});

test('a licence can stand at the top of a source file', () => {
  assert.equal(header('// Copyright X\n//\n// Free to use.\n\n// Code\nint x;'), 'Copyright X\n\nFree to use.');
  assert.equal(header('Copyright X\n\n// not code'), 'Copyright X\n\n// not code');
});

test('fonts are told from the design tokens', () => {
  const css = `
    @font-face { font-family: "Geist"; src: url("geist/fonts/a.woff2"); }
    @font-face { font-family: "Geist Mono"; src: url("geist/fonts/b.woff2"); }
    @font-face { font-family: "Archivo"; src: url("@fontsource-variable/archivo/files/c.woff2"); }
    @font-face { font-family: "Own"; src: url("./own.woff2"); }`;
  assert.deepEqual([...fontFamilies(css)], [['geist', 'Geist'], ['@fontsource-variable/archivo', 'Archivo']]);
});

test('a bundled package that is not listed is found', () => {
  const files = ['/dao/ui/main.tsx', '\0rolldown/runtime.js', '/dao/node_modules/react/index.js', '../node_modules/@a/b/c.woff2', 'C:\\dao\\node_modules\\d\\e.js'];
  assert.deepEqual(unlisted(files, new Set(['react'])), ['@a/b', 'd']);
  assert.deepEqual(unlisted(files, new Set(['react', '@a/b', 'd'])), []);
});

test('everything in this app has a licence text', () => {
  const root = join(import.meta.dirname, '..');
  const packages = [...npmPackages(root), ...shippedCrates(cargoMetadata(root, { offline: true })).flatMap(cratePackages)];
  const { components, texts } = collect(packages, readText(join(root, 'LICENSE')));

  const names = new Set(components.map((c) => c.name));
  for (const name of ['transcribe-cpp', 'ggml', 'Silero VAD', 'miniz', 'tauri', 'react', 'react-dom', 'scheduler', 'lucide-react', 'Geist', 'Archivo']) {
    assert.ok(names.has(name), name);
  }
  for (const name of ['dao', 'speech', 'serde_derive', 'vite']) assert.ok(!names.has(name), name);

  // The About page tells its rows apart by these two.
  assert.equal(new Set(components.map((c) => `${c.name} ${c.version}`)).size, components.length);
  for (const c of components) {
    assert.ok(c.texts.length > 0 && c.texts.every((i) => texts[i]?.length > 80), c.name);
    assert.ok(c.version || ['llamafile', 'YaRN', 'WebView2 Loader'].includes(c.name), c.name);
  }
  assert.equal(texts.filter((text) => text.includes('\uFFFD')).length, 0);
});
