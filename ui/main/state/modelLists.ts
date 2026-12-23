// The services' model lists, as Settings shows them. Kept here, so coming back to a tab shows
// the list at once instead of a flash of "Reading…"; the Rust side keeps them for six hours too.

import { useEffect } from 'react';
import { listOnlineModels, type ModelList, type Settings } from '../../shared/api';
import { useSettings, whenSaved } from './settings';
import { createStore, useStore, type Store } from './store';

export type ListFor = 'languageModel' | 'recognition';

interface Entry {
  /** The service the list is of (and its address for Local and Custom): another one starts over. */
  source: string;
  list: ModelList | null;
  loading: boolean;
}

const SIX_HOURS = 6 * 60 * 60;
const stores: Record<ListFor, Store<Entry | null>> = { languageModel: createStore(null), recognition: createStore(null) };
const latest: Record<ListFor, number> = { languageModel: 0, recognition: 0 };

/** Empty when there is nothing to ask yet: Custom before an address is typed. */
function sourceOf(listFor: ListFor, s: Settings): string {
  if (listFor === 'recognition') return s.recognition;
  const address = s.llmBaseUrl.trim();
  if (s.llmProvider === 'custom' && !address) return '';
  return s.llmProvider === 'local' || s.llmProvider === 'custom' ? `${s.llmProvider} ${address}` : s.llmProvider;
}

const fresh = (list: ModelList | null) =>
  list !== null && list.error === null && list.fetchedAt !== null && Date.now() / 1000 - list.fetchedAt < SIX_HOURS;

async function load(listFor: ListFor, source: string, refresh: boolean) {
  const store = stores[listFor];
  const before = store.get();
  const request = ++latest[listFor];
  store.set({ source, list: before?.source === source ? before.list : null, loading: true });
  let list: ModelList;
  try {
    list = await listOnlineModels(listFor, refresh);
  } catch (error) {
    list = { ...(before?.list ?? { suggested: [], models: [], fetchedAt: null }), error: { cause: 'other', detail: String(error) } };
  }
  // an answer for a service chosen before must not replace the current one's
  if (request === latest[listFor]) store.set({ source, list, loading: false });
}

/**
 * The list for the service chosen in the settings: read when it changes, kept otherwise.
 * `source` is what the current settings point at; the list shown is only ever that one's.
 */
export function useModelList(listFor: ListFor) {
  const source = useSettings((s) => sourceOf(listFor, s));
  const entry = useStore(stores[listFor]);
  // a list that takes a key is not asked for before the note on online services is read
  const accepted = useSettings((s) => s.cloudNoticeAccepted);

  useEffect(() => {
    const kept = stores[listFor].get();
    if (!source || (kept?.source === source && (kept.loading || fresh(kept.list)))) return;
    // the Rust side asks the service the saved settings name, so wait for a change to be saved
    void whenSaved().then(() => load(listFor, source, false));
  }, [listFor, source, accepted]);

  const current = entry?.source === source ? entry : null;
  return {
    list: current?.list ?? null,
    loading: current?.loading ?? source !== '',
    refresh: () => load(listFor, source, true),
  };
}

/** Reads the list again, e.g. once a key is saved: a list shown only with a key may be there now. */
export function reloadModelList(listFor: ListFor) {
  const kept = stores[listFor].get();
  if (kept) void whenSaved().then(() => load(listFor, kept.source, false));
}
