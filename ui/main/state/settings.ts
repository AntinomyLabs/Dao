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

/** What the window shows: the settings as saved, with the changes still being saved on top. */
const store = createStore<Settings | null>(null);
let saved: Settings;
let unsaved: Change[] = [];
let queue: Promise<unknown> = Promise.resolve();

interface Change {
  patch: Partial<Settings>;
  /** An event with it in has come since it was sent. */
  told: boolean;
}

const show = () => store.set(Object.assign({}, saved, ...unsaved.map((change) => change.patch)));

const holds = (settings: Settings, patch: Partial<Settings>) =>
  (Object.keys(patch) as (keyof Settings)[]).every((key) => settings[key] === patch[key]);

export async function loadSettings() {
  saved = await getSettings();
  show();
  // Comes after every change, this window's own too. Newer ones shown already stay on top.
  on('settings-changed', (settings) => {
    saved = settings;
    for (const change of unsaved) change.told ||= holds(settings, change.patch);
    show();
  });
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

/**
 * Shows the new value at once and saves it. If saving fails, the old value comes back. Resolves
 * once that is settled, with whether it was saved.
 */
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
export async function setSettings(patch: Partial<Settings>): Promise<boolean> {
  if (!current().cloudNoticeAccepted && startsOnline(current(), patch)) {
    if (!(await confirmOnline())) return false;
    patch = { ...patch, cloudNoticeAccepted: true };
  }
  return write(patch);
}

async function write(patch: Partial<Settings>): Promise<boolean> {
  const change: Change = { patch, told: false };
  unsaved.push(change);
  show();

  // one save at a time, in the order made
  const answer = queue.then(() => {
    change.told = false;
    return updateSettings(patch);
  });
  queue = answer.catch(() => undefined);

  try {
    const settings = await answer;
    // events come in order, so one that told of this change is as new as this answer, or newer
    if (!change.told) saved = settings;
    return true;
  } catch (error) {
    notifyError(error);
    return false;
  } finally {
    // saved, or taken back: only this change, with the others still on top
    unsaved = unsaved.filter((other) => other !== change);
    show();
  }
}
