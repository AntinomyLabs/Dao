// The settings, loaded once and shared by every page. Each control reads its own field with
// useSetting and saves only that field with setSetting. Every save passes one guard: a change
// that would start sending audio or text online asks first, once (see online.ts).

import { getSettings, on, updateSettings, type Settings } from '../../shared/api';
import { confirmOnline } from './cloudNotice';
import { notifyError } from './notices';
import { startsOnline } from './online';
import { createStore, useStore } from './store';

type KeysOfType<V> = { [K in keyof Settings]: Settings[K] extends V ? K : never }[keyof Settings];
export type BooleanSetting = KeysOfType<boolean>;
export type StringSetting = KeysOfType<string>;

const store = createStore<Settings | null>(null);
let latestSave = 0;
let queue: Promise<unknown> = Promise.resolve();

export async function loadSettings() {
  store.set(await getSettings());
  // changed elsewhere, e.g. from the tray menu
  on('settings-changed', (settings) => store.set(settings));
}

function current(): Settings {
  const settings = store.get();
  if (!settings) throw new Error('Settings are used before they are loaded.');
  return settings;
}

export function useSetting<K extends keyof Settings>(key: K): Settings[K] {
  return useStore(store, (settings) => settings![key]);
}

/** A value worked out from several fields. Like useStore's, it must be stable: a primitive or a field. */
export const useSettings = <S>(select: (settings: Settings) => S): S => useStore(store, (settings) => select(settings!));

/** Settles once every change shown so far is saved, e.g. before asking the Rust side about them. */
export const whenSaved = (): Promise<unknown> => queue;

/** Reads a field outside React, e.g. in an event handler. */
export const getSetting = <K extends keyof Settings>(key: K): Settings[K] => current()[key];

/** Shows the new value at once and saves it. If saving fails, the old value comes back. */
export function setSetting<K extends keyof Settings>(key: K, value: Settings[K]) {
  const patch: Partial<Settings> = {};
  patch[key] = value;
  return setSettings(patch);
}

/**
 * Several fields that belong together, saved in one call. If they would start sending something
 * online before the note on that was read, the note comes first; cancelled, nothing is saved and
 * the control shows the stored value again.
 */
export async function setSettings(patch: Partial<Settings>): Promise<void> {
  if (!current().cloudNoticeAccepted && startsOnline(current(), patch)) {
    if (!(await confirmOnline())) return;
    patch = { ...patch, cloudNoticeAccepted: true };
  }
  return write(patch);
}

function write(patch: Partial<Settings>): Promise<void> {
  const before = current();
  store.set({ ...before, ...patch });

  // one save at a time, so each answer already holds every earlier change
  const save = ++latestSave;
  const saved = queue.then(() => updateSettings(patch));
  queue = saved.catch(() => undefined);

  return saved.then(
    (settings) => {
      // an older answer must not undo a newer change shown meanwhile
      if (save === latestSave) store.set(settings);
    },
    (error: unknown) => {
      const keys = Object.keys(patch) as (keyof Settings)[];
      const revert = Object.fromEntries(keys.map((key) => [key, before[key]])) as Partial<Settings>;
      store.set({ ...current(), ...revert });
      notifyError(error);
    },
  );
}
