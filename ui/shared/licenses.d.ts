/** What the app is made of, with its licences. Collected by scripts/licenses.js in every build. */
declare module 'virtual:licenses' {
  export interface Component {
    name: string;
    /** Empty for code inside another package that does not say. */
    version: string;
    /** As the package states it, SPDX, e.g. "MIT OR Apache-2.0". */
    license: string;
    /** Where its source is; null when the package names no place. */
    url: string | null;
    /** Indexes into `texts`: its licence and notice files. Never empty. */
    texts: number[];
  }
  /** Sorted by name, case-insensitively. */
  export const components: Component[];
  /** Each distinct text once. */
  export const texts: string[];
}
