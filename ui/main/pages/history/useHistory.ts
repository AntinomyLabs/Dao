// The history list while the History page is open: loaded on arrival, new dictations added on
// top as they finish.

import { useCallback, useEffect, useState } from 'react';
import { clearHistory, deleteHistoryItem, getHistory, on, type HistoryItem } from '../../../shared/api';
import { lastDictation } from '../../state/dictation';
import { notifyError } from '../../state/notices';
import { getSetting } from '../../state/settings';

export function useHistory() {
  const [items, setItems] = useState<HistoryItem[] | null>(null);

  useEffect(() => {
    let open = true;
    getHistory().then((list) => open && setItems(list), notifyError);
    const stop = on('dictation-done', (item) => {
      if (getSetting('saveHistory')) setItems((list) => list && [item, ...list]);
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
      if (lastDictation.get()?.id === id) lastDictation.set(null);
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
    }
  };

  return { items, remove, clear };
}
