// What the History page shows: the search and the All / Cleaned up choice, then runs of one day.

import type { HistoryItem } from '../../../shared/api';

export type Filter = 'all' | 'cleaned';

export function narrow(items: HistoryItem[], query: string, filter: Filter) {
  const q = query.trim().toLowerCase();
  return items.filter(
    (item) =>
      (filter === 'all' || (item.recognized !== null && item.original === null)) &&
      (!q || [item.text, item.recognized, item.original, item.app].some((field) => field?.toLowerCase().includes(q))),
  );
}

/** The items in runs of one calendar day; the list is newest first, so a day is one run. */
export function byDay(items: HistoryItem[]) {
  const days: { key: string; at: number; items: HistoryItem[] }[] = [];
  for (const item of items) {
    const key = new Date(item.at).toDateString();
    const last = days.at(-1);
    if (last?.key === key) last.items.push(item);
    else days.push({ key, at: item.at, items: [item] });
  }
  return days;
}
