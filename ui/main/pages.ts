// Every page of the main window, by id. The order and ids are in state/navigation.ts.

import type { ComponentType } from 'react';
import { About } from './pages/about/About';
import { Dictionary } from './pages/dictionary/Dictionary';
import { History } from './pages/history/History';
import { Home } from './pages/home/Home';
import { Settings } from './pages/settings/Settings';
import type { PageId } from './state/navigation';

export const PAGES: Record<PageId, ComponentType> = {
  home: Home,
  history: History,
  dictionary: Dictionary,
  settings: Settings,
  about: About,
};
