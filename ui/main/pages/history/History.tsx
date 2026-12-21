import { History as HistoryIcon, SearchX } from 'lucide-react';
import { useMemo, useState } from 'react';
import { PageHeader } from '../../components/PageHeader';
import { Section } from '../../components/Section';
import { useLang, useT } from '../../i18n';
import { day } from '../../lib/format';
import { HistoryBar } from './HistoryBar';
import { HistoryRow } from './HistoryRow';
import { byDay, narrow, type Filter } from './filter';
import { useNow } from '../../state/useNow';
import { useHistory } from './useHistory';
import './history.css';

export function History() {
  const t = useT();
  const lang = useLang();
  const { items, remove, clear } = useHistory();
  // a window left open overnight: what was today is now yesterday
  const now = useNow();
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState<Filter>('all');
  const days = useMemo(() => items && byDay(narrow(items, query, filter)), [items, query, filter]);
  const count = items?.length ?? 0;

  return (
    <>
      <PageHeader title={t.history.title} lead={t.history.lead} />
      <HistoryBar count={count} query={query} onQuery={setQuery} filter={filter} onFilter={setFilter} onClear={clear} />

      {items && count === 0 && (
        <p className="card empty">
          <HistoryIcon />
          {t.history.empty}
        </p>
      )}
      {count > 0 && days?.length === 0 && (
        <p className="empty">
          <SearchX />
          {t.history.noMatch}
        </p>
      )}
      {days?.map((run) => (
        <Section key={run.key} title={day(run.at, lang, t.history, now)}>
          {run.items.map((item) => (
            <HistoryRow key={item.id} item={item} onDelete={remove} />
          ))}
        </Section>
      ))}
    </>
  );
}
