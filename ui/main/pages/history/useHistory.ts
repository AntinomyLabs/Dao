// The history list while the History page is open: loaded on arrival, new dictations added on
// top as they finish. One recognized after all takes the place of its failed attempt.

import { useCallback, useEffect, useState } from 'react';
import { clearHistory, deleteHistoryItem, getHistory, on, type HistoryItem } from '../../../shared/api';
import { isPractice, lastDictation, readLastDictation } from '../../state/dictation';
import { notifyError } from '../../state/notices';
import { getSetting } from '../../state/settings';

const put = (list: HistoryItem[], item: HistoryItem) =>
  list.some((other) => other.id === item.id) ? list.map((other) => (other.id === item.id ? item : other)) : [item, ...list];

export function useHistory() {
  const [items, setItems] = useState<HistoryItem[] | null>(null);

  useEffect(() => {
    let open = true;
    getHistory().then((list) => open && setItems(list), notifyError);
    const stop = on('dictation-done', (item) => {
      // what became of the walkthrough's sample is not kept
      const isNew = getSetting('saveHistory') && !isPractice(item);
      setItems((list) => {
        const isHere = list?.some((other) => other.id === item.id);
        return list && (isHere || isNew) ? put(list, item) : list;
      });
    });
    return () => {
      open = false;
      void stop.then((unlisten) => unlisten());
    };
  }, []);

  // stable, so rows that did not change are not drawn again
  const remove = useCallback(async (id: string) => {
    try {
      await deleteHistoryItem(id);
      setItems((list) => list && list.filter((item) => item.id !== id));
      if (lastDictation.get()?.id === id) await readLastDictation();
    } catch (error) {
      notifyError(error);
    }
  }, []);

  const clear = async () => {
    try {
      await clearHistory();
      setItems([]);
      lastDictation.set(null);
    } catch (error) {
      notifyError(error);
      // part of it may be gone all the same
      getHistory().then(setItems, notifyError);
    }
  };

  return { items, remove, clear };
}
