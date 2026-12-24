// @ts-check
// The module `virtual:licenses` (typed in ui/shared/licenses.d.ts): what the app is made of and
// the licences that must go along with it, collected anew in every build from what is built in.

import { join } from 'node:path';
import { cargoMetadata, cratePackages, npmPackages, readText, shippedCrates } from './licenses-packages.js';
import { collect } from './licenses-texts.js';

const ROOT = join(import.meta.dirname, '..');
const ID = 'virtual:licenses';

/** @returns {import('vite').Plugin} */
export default function licenses() {
  let building = true;
  /** @type {Set<string> | null} npm packages listed, once the module has been asked for. */
  let listed = null;

  return {
    name: 'licenses',
    configResolved(config) {
      building = config.command === 'build';
    },
    resolveId(id) {
      if (id === ID) return `\0${ID}`;
    },
    load(id) {
      if (id !== `\0${ID}`) return;
      const npm = npmPackages(ROOT);
      listed = new Set(npm.map((p) => p.id));
      /** @type {import('./licenses-packages.js').Crate[]} */
      let crates = [];
      try {
        // A build needs every crate anyway; looking at the page in a browser must not download any.
        crates = shippedCrates(cargoMetadata(ROOT, { offline: !building }));
      } catch (error) {
        // Working on the UI alone needs no Rust and no crates. A package without its licences must not get out.
        if (building) throw error;
        this.warn(`The Rust part is missing from the licences. ${error}`);
      }
      const { components, texts, rebuilt } = collect([...npm, ...crates.flatMap(cratePackages)], readText(join(ROOT, 'LICENSE')));
      if (building) this.info(`${components.length} components. Without a licence file of their own: ${rebuilt.join(', ')}`);
      return `export const components = ${JSON.stringify(components)};\nexport const texts = ${JSON.stringify(texts)};`;
    },
    generateBundle(_, bundle) {
      if (!listed) return;
      const assets = Object.values(bundle).flatMap((f) => (f.type === 'asset' ? f.originalFileNames : []));
      const missing = unlisted([...this.getModuleIds(), ...assets], listed);
      if (missing.length > 0) this.error(`Bundled, but not among the licences: ${missing.join(', ')}. See npmPackages.`);
    },
  };
}

/**
 * The npm packages that bundled files come from and that are not listed.
 * @param {string[]} files
 * @param {Set<string>} listed
 */
export function unlisted(files, listed) {
  const names = files
    // Helpers of the bundler itself start with \0.
    .filter((file) => !file.startsWith('\0'))
    .map((file) => /.*node_modules\/((?:@[^/]+\/)?[^/]+)\//.exec(file.replaceAll('\\', '/'))?.[1]);
  return [...new Set(names)].filter((name) => name !== undefined && !listed.has(name));
}
