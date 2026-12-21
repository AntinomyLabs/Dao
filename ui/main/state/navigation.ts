// Which page is open, and which tab inside it. A store rather than props, so any page can
// send the user somewhere else ("Turn it on in Settings").

import { createStore, useStore } from './store';

/** The sidebar, in order. A new page is one id here, one component in pages.ts and its strings. */
export const PAGE_IDS = ['home', 'history', 'dictionary', 'settings', 'about'] as const;
export type PageId = (typeof PAGE_IDS)[number];

interface Place {
  page: PageId;
  /** A tab inside the page, e.g. 'permissions' in Settings. */
  tab: string | null;
}

export const navigation = createStore<Place>({ page: 'home', tab: null });

export const go = (page: PageId, tab: string | null = null) => navigation.set({ page, tab });

export const usePage = () => useStore(navigation, (place) => place.page);
export const useTab = () => useStore(navigation, (place) => place.tab);
