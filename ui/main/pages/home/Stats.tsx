import { Clock, MessageSquareText, Type, type LucideIcon } from 'lucide-react';
import { useMemo, type ReactNode } from 'react';
import { useLang, useT } from '../../i18n';
import { useHistory } from '../history/useHistory';
import { duration, totals } from './totals';

/** Three small cards: how often, how much, and how long you have dictated. */
export function Stats() {
  const t = useT();
  const lang = useLang();
  const { items } = useHistory();
  const sum = useMemo(() => totals(items ?? []), [items]);
  const number = new Intl.NumberFormat(lang === 'zh' ? 'zh-CN' : 'en');

  return (
    <div className="stats flow">
      <Stat icon={MessageSquareText} label={t.home.dictations} value={number.format(sum.dictations)} />
      <Stat icon={Type} label={t.home.words} value={number.format(sum.words)} />
      <Stat icon={Clock} label={t.home.spoken} value={duration(sum.seconds, t.home.units)}>
        {sum.savedMinutes > 0 && (
          <span className="stat-extra" title={t.home.savedNote}>
            {t.home.saved(sum.savedMinutes)}
          </span>
        )}
      </Stat>
    </div>
  );
}

function Stat({ icon: Icon, label, value, children }: { icon: LucideIcon; label: string; value: string; children?: ReactNode }) {
  return (
    <div className="card stat">
      <span className="stat-icon">
        <Icon />
      </span>
      <p className="stat-value num">{value}</p>
      <p className="stat-label">
        {label}
        {children}
      </p>
    </div>
  );
}
