// @ts-check
// What ends up in the app for the system it is built for: Rust crates, code by others inside them,
// and npm packages.

import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';

/** @typedef {import('./licenses-texts.js').Package} Package */
/** @typedef {import('./licenses-texts.js').File} File */
/** @typedef {{ name: string, version: string, license: string | null, repository: string | null, homepage: string | null, authors: string[], manifest_path: string, features: string[] }} Crate */

/**
 * Code by others inside a crate that is worth a line of its own. The text is the one in `file`, or
 * the standard wording with the `holders` where the crate has none. Any other licence file deeper
 * in a crate is added to the crate itself.
 * @type {Record<string, { name: string, license: string, url: string, file?: string, holders?: string[], version?: [string, RegExp] }[]>}
 */
const PARTS = {
  'transcribe-cpp-sys': [
    {
      name: 'ggml',
      license: 'MIT',
      url: 'https://github.com/ggml-org/ggml',
      file: 'ggml/LICENSE',
      version: ['ggml/CMakeLists.txt', /VERSION_MAJOR (\d+)\)\s+set\(GGML_VERSION_MINOR (\d+)\)\s+set\(GGML_VERSION_PATCH (\d+)\)/],
    },
    {
      name: 'Silero VAD',
      license: 'MIT',
      url: 'https://github.com/snakers4/silero-vad',
      file: 'src/third_party/silero_vad/LICENSE',
      version: ['src/third_party/silero_vad/UPSTREAM', /^Version: silero-vad ([\d.]+)/m],
    },
    {
      name: 'miniz',
      license: 'MIT',
      url: 'https://github.com/richgel999/miniz',
      file: 'src/third_party/miniz/LICENSE',
      version: ['src/third_party/miniz/UPSTREAM', /^release:\s+([\d.]+)/m],
    },
    // These two state their licence only in ggml's source code.
    { name: 'llamafile', license: 'MIT', url: 'https://github.com/mozilla-ai/llamafile', file: 'ggml/src/ggml-cpu/llamafile/sgemm.cpp' },
    { name: 'YaRN', license: 'MIT', url: 'https://github.com/jquesnelle/yarn', holders: ['2023 Jeffrey Quesnelle and Bowen Peng'] },
  ],
  'webview2-com-sys': [
    // Microsoft's own library, linked into the Windows app.
    {
      name: 'WebView2 Loader',
      license: 'BSD-3-Clause',
      url: 'https://www.nuget.org/packages/Microsoft.Web.WebView2',
      holders: ['Microsoft Corporation. All rights reserved.'],
    },
  ],
};

/**
 * Copyright holders of crates that name none, as the licence files in their repositories do.
 * @type {Record<string, string[]>}
 */
const HOLDERS = {
  'https://github.com/madsmtm/objc2': ['Mads Marquart'],
  'https://github.com/wravery/webview2-rs': ['2021 Bill Avery'],
};

/**
 * Folders of a crate that are not built into the app, so their licences do not apply to it.
 * @param {Crate} crate
 */
function unused(crate) {
  // Without this feature, the system's libdbus is used and not the copy in the crate.
  return crate.name === 'libdbus-sys' && !crate.features.includes('vendored') ? ['vendor/'] : [];
}

/**
 * The crates Cargo builds for this system. Throws if it cannot say. With `offline`, also when some
 * of them are not on this computer, which Cargo would otherwise download.
 * @param {string} root
 * @param {{ offline: boolean }} options
 */
export function cargoMetadata(root, { offline }) {
  const run = (/** @type {string} */ command, /** @type {string[]} */ args) => {
    try {
      return execFileSync(command, args, { cwd: root, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'pipe'] });
    } catch (error) {
      const { stderr, message } = /** @type {Error & { stderr?: string }} */ (error);
      throw new Error(`${command} ${args[0]} failed: ${stderr || message}`);
    }
  };
  // Tauri says what it builds for; "universal" is its own name for both kinds of Mac.
  const target = process.env.TAURI_ENV_TARGET_TRIPLE || /^host: (.+)$/m.exec(run('rustc', ['-vV']))?.[1] || '';
  const triples = target === 'universal-apple-darwin' ? ['aarch64-apple-darwin', 'x86_64-apple-darwin'] : [target];
  const platforms = triples.flatMap((triple) => ['--filter-platform', triple]);
  return JSON.parse(run('cargo', ['metadata', '--format-version', '1', '--locked', ...(offline ? ['--offline'] : []), ...platforms]));
}

/**
 * The crates that are linked into the app: what our own depend on, without what only runs while
 * building (build scripts, macros) or testing. A crate that is needed for building here and for
 * running on another system is counted in, since Cargo does not tell the two apart.
 * @param {any} metadata
 * @returns {Crate[]}
 */
export function shippedCrates(metadata) {
  const packages = new Map(metadata.packages.map((/** @type {any} */ p) => [p.id, p]));
  const nodes = new Map(metadata.resolve.nodes.map((/** @type {any} */ n) => [n.id, n]));
  const isMacro = (/** @type {any} */ p) => p.targets.some((/** @type {any} */ t) => t.kind.includes('proc-macro'));
  const seen = new Set();
  const queue = [...metadata.workspace_members];
  while (queue.length > 0) {
    const id = queue.pop();
    if (seen.has(id) || isMacro(packages.get(id))) continue;
    seen.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id).deps) {
      if (dep_kinds.some((/** @type {any} */ k) => k.kind === null)) queue.push(pkg);
    }
  }
  for (const id of metadata.workspace_members) seen.delete(id);
  // The features that are on, instead of all it has.
  return [...seen].map((id) => ({ ...packages.get(id), features: nodes.get(id).features }));
}

/**
 * A crate and the parts inside it.
 * @param {Crate} crate
 * @returns {Package[]}
 */
export function cratePackages(crate) {
  const { name, version, license, manifest_path } = crate;
  const dir = dirname(manifest_path);
  const url = sourceUrl(crate);
  const authors = crate.authors.length > 0 ? crate.authors : (HOLDERS[url ?? ''] ?? []);
  const parts = PARTS[name] ?? [];
  const files = licenseFiles(dir, unused(crate)).filter((f) => !parts.some((p) => p.file === f.path));
  return [
    { name, version, license, url, authors, files },
    ...parts.map((part) => ({
      name: part.name,
      version: part.version ? versionIn(join(dir, part.version[0]), part.version[1]) : '',
      license: part.license,
      url: part.url,
      authors: part.holders ?? [],
      files: part.file ? [{ path: 'LICENSE', text: header(readText(join(dir, part.file))) }] : [],
    })),
  ];
}

/** @param {string} path @param {RegExp} pattern */
const versionIn = (path, pattern) => pattern.exec(readText(path))?.slice(1).join('.') ?? '';

/**
 * The comment a source file begins with, or a licence file as it is.
 * @param {string} text
 */
export function header(text) {
  const comment = /^(\/\/.*\n)+/.exec(text);
  return comment ? comment[0].replace(/^\/\/ ?/gm, '').trimEnd() : text;
}

/**
 * What `dependencies` in package.json brings, and the fonts the design tokens load.
 * @param {string} root
 * @returns {(Package & { id: string })[]} `id` is the name on npm; a font goes by its own name.
 */
export function npmPackages(root) {
  const read = (/** @type {string} */ dir) => JSON.parse(readText(join(dir, 'package.json')));
  const fonts = fontFamilies(readText(join(root, 'ui/shared/tokens.css')));
  /** @type {Map<string, Package & { id: string }>} */
  const found = new Map();
  const queue = [...Object.keys(read(root).dependencies), ...fonts.keys()].map((id) => ({ id, from: root }));
  for (const { id, from } of queue) {
    // npm puts a package next to the one that needs it only if the shared one does not fit.
    const dir = [from, root].map((d) => join(d, 'node_modules', id)).find((d) => existsSync(d));
    if (!dir) throw new Error(`${id} is not in node_modules. Run npm install.`);
    if (found.has(dir)) continue;
    const { version, license = null, author, dependencies = {}, ...rest } = read(dir);
    const authors = [author?.name ?? author].filter(Boolean);
    found.set(dir, { id, name: fonts.get(id) ?? id, version, license, url: sourceUrl(rest), authors, files: licenseFiles(dir) });
    queue.push(...Object.keys(dependencies).map((name) => ({ id: name, from: dir })));
  }
  return [...found.values()];
}

/**
 * The npm package behind each `@font-face`, with the first family it is used for.
 * @param {string} css
 */
export function fontFamilies(css) {
  /** @type {Map<string, string>} */
  const fonts = new Map();
  for (const [, face] of css.matchAll(/@font-face\s*{([^}]*)}/g)) {
    const family = /font-family:\s*["']?([^"';]+)/.exec(face)?.[1];
    const id = /url\(["']?((?:@[^/]+\/)?[^/."')]+)\//.exec(face)?.[1];
    if (family && id && !fonts.has(id)) fonts.set(id, family);
  }
  return fonts;
}

/**
 * Where a package says its source is.
 * @param {{ repository?: string | { url: string } | null, homepage?: string | null }} manifest
 */
function sourceUrl({ repository, homepage }) {
  const url = typeof repository === 'string' ? repository : repository?.url;
  return url?.replace(/^git\+/, '').replace(/\.git$/, '') || homepage || null;
}

const LICENSE_FILE = /^((un)?licen[cs]e|copying|copyright|notice|third[-_]?party)/i;
/** Not `copying.rs` or the script of an icon named copyright; `LICENSE-2.0` and `COPYING.LESSER` are fine. */
const OTHER_FILE = /\.(?!(txt|md|rst|markdown)$)[a-z]\w*$/;
/** Folders with nothing that is built into the app. */
const ASIDE = /(^|\/)(node_modules|tests?|benches|examples|assets|docs?)\//;

/**
 * The licence and notice files of a package, also those of code it took over into a folder.
 * @param {string} dir
 * @param {string[]} [unused]
 * @returns {File[]}
 */
export function licenseFiles(dir, unused = []) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENSE_FILE.test(entry.name) && !OTHER_FILE.test(entry.name))
    .map((entry) => relative(dir, join(entry.parentPath, entry.name)).replaceAll('\\', '/'))
    .filter((path) => !ASIDE.test(path) && !unused.some((folder) => path.startsWith(folder)))
    .sort()
    .map((path) => ({ path, text: readText(join(dir, path)) }));
}

/** @param {string} path */
export function readText(path) {
  return readFileSync(path, 'utf8').replace(/^\uFEFF/, '').replace(/\r\n?/g, '\n').replace(/^\s*\n/, '').trimEnd();
}
