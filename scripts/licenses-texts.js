// @ts-check
// Which licence texts each component comes with. Pure: the files are read in licenses-packages.js.

/**
 * @typedef {{ path: string, text: string }} File  `path` is relative to the package.
 * @typedef {object} Package
 * @property {string} name
 * @property {string} version
 * @property {string | null} license
 * @property {string | null} url
 * @property {string[]} authors
 * @property {File[]} files  Its licence and notice files.
 * @typedef {{ name: string, version: string, license: string, url: string | null, texts: number[] }} Component
 */

/**
 * One component for each package, and each distinct text once. `rebuilt` names the packages that
 * came without a licence file. Throws, naming every package, if some are left without a text.
 * @param {Package[]} packages
 * @param {string} apache The text of Apache-2.0.
 */
export function collect(packages, apache) {
  /** @type {string[]} */
  const texts = [];
  const known = new Map();
  const add = (/** @type {string} */ text) => {
    // Copies differ in line breaks and indentation; another copyright line is another text.
    const key = text.replace(/\s+/g, ' ').trim();
    if (!known.has(key)) known.set(key, texts.push(text) - 1);
    return known.get(key);
  };

  /** @type {Component[]} */
  const components = [];
  const rebuilt = [];
  const problems = [];
  for (const pkg of [...packages].sort(byName)) {
    const { name, version, license, url } = pkg;
    const own = license && fromFiles(pkg, apache);
    const found = own || (license && withoutFile(pkg, packages, apache));
    if (!found) {
      problems.push(`${name} ${version} (${license || 'states no licence'})`);
      continue;
    }
    if (!own) rebuilt.push(`${name} ${version}`.trim());
    components.push({ name, version, license, url, texts: [...new Set(found.map(add))] });
  }
  if (problems.length > 0) throw new Error(`No licence text for ${problems.join(', ')}. See scripts/licenses-texts.js.`);
  return { components, texts, rebuilt };
}

/** @param {Package} a @param {Package} b */
function byName(a, b) {
  const [x, y] = [a, b].map((p) => `${p.name.toLowerCase()} ${p.version}`);
  return x < y ? -1 : x > y ? 1 : 0;
}

/**
 * The licences to choose from, or null when several apply at once.
 * @param {string} license
 */
export function choices(license) {
  if (/\bAND\b/.test(license)) return null;
  return license.replace(/[()]/g, '').split(/\s+OR\s+|\s*\/\s*/);
}

/**
 * Notices, and the licences of code taken from elsewhere, stay whatever licence is chosen.
 * @param {File} file
 */
const isNotice = ({ path }) => path.includes('/') || /^(notice|copyright|(licen[cs]es?[-_])?third)/i.test(path);

/** @param {Package} pkg @param {string} apache @returns {string[] | null} */
function fromFiles(pkg, apache) {
  const options = choices(pkg.license ?? '');
  // One text for the hundreds of packages that offer it, instead of an MIT text for each author.
  if (options && options.length > 1 && options.includes('Apache-2.0')) {
    return [apache, ...pkg.files.filter(isNotice).map((f) => f.text)];
  }
  return pkg.files.every(isNotice) ? null : pkg.files.map((f) => f.text);
}

/** @param {Package} pkg @param {Package[]} packages @param {string} apache @returns {string[] | null} */
function withoutFile(pkg, packages, apache) {
  const notices = pkg.files.map((f) => f.text);
  // The file of a package from the same repository. The MPL names no holder, so any copy will do.
  const twin = packages.find(
    (other) =>
      other.license === pkg.license &&
      (pkg.license === 'MPL-2.0' || (pkg.url && other.url === pkg.url)) &&
      !other.files.every(isNotice),
  );
  if (twin) return [...twin.files.filter((f) => !isNotice(f)).map((f) => f.text), ...notices];

  for (const id of choices(pkg.license ?? '') ?? []) {
    if (id === 'Apache-2.0') return [apache, ...notices];
    if (WORDING[id] && pkg.authors.length > 0) {
      const holders = pkg.authors.map((a) => `Copyright (c) ${a.replace(/\s*<.*>/, '')}`);
      return [`${holders.join('\n')}\n\n${WORDING[id]}`, ...notices];
    }
  }
  return null;
}

const BSD_CONDITIONS = `Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.
`;

const BSD_DISCLAIMER = `
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.`;

/**
 * The standard wording, which follows the copyright lines.
 * @type {Record<string, string>}
 */
const WORDING = {
  MIT: `Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`,

  ISC: `Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.`,

  'BSD-2-Clause': BSD_CONDITIONS + BSD_DISCLAIMER,

  'BSD-3-Clause': `${BSD_CONDITIONS}
3. Neither the name of the copyright holder nor the names of its contributors
   may be used to endorse or promote products derived from this software
   without specific prior written permission.
${BSD_DISCLAIMER}`,
};
