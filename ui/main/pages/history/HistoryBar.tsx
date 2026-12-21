import { Info, Search } from 'lucide-react';
import { Button } from '../../components/Button';
import { Choice } from '../../components/Choice';
import { ConfirmButton } from '../../components/ConfirmButton';
import { useT } from '../../i18n';
import { go } from '../../state/navigation';
import { useSetting } from '../../state/settings';
import type { Filter } from './filter';

interface Props {
  count: number;
  query: string;
  onQuery: (query: string) => void;
  filter: Filter;
  onFilter: (filter: Filter) => void;
  onClear: () => void;
}

/** Search, filter and Clear all above the list, and a note when history is not being saved. */
export function HistoryBar({ count, query, onQuery, filter, onFilter, onClear }: Props) {
  const t = useT();
  const saving = useSetting('saveHistory');
  return (
    <div className="flow">
      {!saving && (
        <div className="banner history-off" role="status">
          <Info />
          <p>{t.history.off}</p>
          <Button small label={t.history.turnOn} onClick={() => go('settings', 'general')} />
        </div>
      )}
      {count > 0 && (
        <div className="history-bar">
          <label className="with-icon history-search">
            <Search />
            <input className="input" type="search" value={query} onChange={(e) => onQuery(e.target.value)} placeholder={t.history.search} aria-label={t.history.search} />
          </label>
          <Choice
            name="history-filter"
            value={filter}
            options={[
              { value: 'all', label: t.history.all },
              { value: 'cleaned', label: t.history.cleaned },
            ]}
            onChange={onFilter}
          />
          <span className="grow" />
          <span className="history-count num">{t.history.count(count)}</span>
          <ConfirmButton variant="quiet" small label={t.history.clear} confirmLabel={t.history.clearConfirm} onConfirm={onClear} />
        </div>
      )}
    </div>
  );
}
