import { ChevronDown, Trash2 } from 'lucide-react';
import { memo, useState } from 'react';
import type { HistoryItem } from '../../../shared/api';
import { CopyButton } from '../../components/CopyButton';
import { IconButton } from '../../components/IconButton';
import { useLang, useT } from '../../i18n';
import { clock, seconds } from '../../lib/format';

interface Props {
  item: HistoryItem;
  onDelete: (id: string) => void;
}

/** One dictation. When the language model changed the text, what was heard can be shown and copied. */
export const HistoryRow = memo(function HistoryRow({ item, onDelete }: Props) {
  const t = useT();
  const lang = useLang();
  const [showHeard, setShowHeard] = useState(false);
  const heard = item.recognized !== null && item.recognized !== item.text ? item.recognized : null;

  return (
    <div className="h-row">
      <time className="h-time num" dateTime={new Date(item.at).toISOString()}>
        {clock(item.at, lang)}
      </time>
      <div className="h-body">
        <p className="h-text selectable">{item.text}</p>
        <p className="h-meta">
          {item.app && <span>{item.app}</span>}
          <span className="num">{seconds(item.seconds)}</span>
          {heard && (
            <button type="button" className="h-toggle" aria-expanded={showHeard} onClick={() => setShowHeard(!showHeard)}>
              {t.history.cleaned}
              <ChevronDown />
            </button>
          )}
        </p>
        {heard && showHeard && (
          <div className="h-heard">
            <p className="h-heard-label">{t.history.heard}</p>
            <p className="selectable">{heard}</p>
            <CopyButton text={heard} label={t.history.copyHeard} />
          </div>
        )}
      </div>
      <div className="h-actions">
        <CopyButton text={item.text} iconOnly />
        <IconButton icon={Trash2} danger label={t.common.delete} onClick={() => onDelete(item.id)} />
      </div>
    </div>
  );
});
