import { ChevronDown, RotateCw, Trash2 } from 'lucide-react';
import { memo, useState } from 'react';
import type { HistoryItem } from '../../../shared/api';
import { messageStrings, reason } from '../../../shared/messages';
import { Button } from '../../components/Button';
import { CopyButton } from '../../components/CopyButton';
import { IconButton } from '../../components/IconButton';
import { useLang, useT } from '../../i18n';
import { clock, seconds } from '../../lib/format';
import { retry, retrying } from '../../state/retries';
import { useStore } from '../../state/store';

interface Props {
  item: HistoryItem;
  onDelete: (id: string) => void;
}

/**
 * One dictation. When the language model changed the text, what was heard can be shown and
 * copied; for a rewrite, what was said to do and the text as it was. One whose recognition failed
 * says why, and can be tried again.
 */
export const HistoryRow = memo(function HistoryRow({ item, onDelete }: Props) {
  const t = useT();
  const lang = useLang();
  const [showHeard, setShowHeard] = useState(false);
  const isRetried = useStore(retrying, (ids) => ids.includes(item.id));
  const { original } = item;
  const heard = item.recognized !== null && item.recognized !== item.text ? item.recognized : null;

  return (
    <div className="h-row">
      <time className="h-time num" dateTime={new Date(item.at).toISOString()}>
        {clock(item.at, lang)}
      </time>
      <div className="h-body">
        {item.failed ? <Failed item={item} isRetried={isRetried} /> : <p className="h-text selectable">{item.text}</p>}
        <p className="h-meta">
          {item.app && <span>{item.app}</span>}
          <span className="num">{seconds(item.seconds)}</span>
          {heard && (
            <button type="button" className="h-toggle" aria-expanded={showHeard} onClick={() => setShowHeard(!showHeard)}>
              {original === null ? t.history.cleaned : t.history.rewritten}
              <ChevronDown />
            </button>
          )}
        </p>
        {heard && showHeard && (
          <div className="h-heard">
            <p className="h-heard-label">{original === null ? t.history.heard : t.history.told}</p>
            <p className="selectable">{heard}</p>
            {original !== null && (
              <>
                <p className="h-heard-label">{t.history.original}</p>
                <p className="selectable">{original}</p>
              </>
            )}
            <CopyButton text={original ?? heard} label={original === null ? t.history.copyHeard : t.history.copyOriginal} />
          </div>
        )}
      </div>
      <div className="h-actions">
        {!item.failed && <CopyButton text={item.text} iconOnly />}
        <IconButton icon={Trash2} danger label={t.common.delete} disabled={isRetried} onClick={() => onDelete(item.id)} />
      </div>
    </div>
  );
});

/** In place of the text: why there is none, and Retry. When that works, the text comes with the item. */
function Failed({ item, isRetried }: { item: HistoryItem; isRetried: boolean }) {
  const t = useT();
  const lang = useLang();
  return (
    <div className="h-failed">
      <p title={t.history.failedNote}>{[t.history.failed, reason(item.failed!, messageStrings(lang))].filter(Boolean).join(' · ')}</p>
      <Button small icon={RotateCw} label={isRetried ? t.history.retrying : t.history.retry} busy={isRetried} onClick={() => retry(item.id)} />
    </div>
  );
}
