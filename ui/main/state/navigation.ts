// Which page is open, and which tab inside it. A store rather than props, so any page can
// send the user somewhere else ("Turn it on in Settings").

import { on } from '../../shared/api';
import { createStore, useStore } from './store';

/** The sidebar, in order. A new page is one id here, one component in pages.ts and its strings. */
export const PAGE_IDS = ['home', 'history', 'dictionary', 'settings', 'about'] as const;
export type PageId = (typeof PAGE_IDS)[number];

interface Place {
  page: PageId;
  /** A tab inside the page, e.g. 'permissions' in Settings. */
  tab: string | null;
}

/** "settings/dictate", as the tray's menu names a page; Home for anything unknown. */
function named(place: string): Place {
  const [name, tab = null] = place.split('/');
  const page = PAGE_IDS.find((id) => id === name);
  return page ? { page, tab } : { page: 'home', tab: null };
}

// a window opened from the tray's menu has the page in its address
export const navigation = createStore<Place>(named(location.hash.slice(1)));

export const go = (page: PageId, tab: string | null = null) => navigation.set({ page, tab });

export const listenForPages = () => on('open-page', (place) => navigation.set(named(place)));

export const usePage = () => useStore(navigation, (place) => place.page);
export const useTab = () => useStore(navigation, (place) => place.tab);
