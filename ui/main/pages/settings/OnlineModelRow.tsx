import type { ModelList } from '../../../shared/api';
import { messageStrings, reason } from '../../../shared/messages';
import { Button } from '../../components/Button';
import { Row } from '../../components/Row';
import { useLang, useT } from '../../i18n';
import { timeAgo } from '../../lib/format';
import { shortName } from '../../lib/models';
import { useModelList, type ListFor } from '../../state/modelLists';
import { setSetting, useSetting } from '../../state/settings';
import { useNow } from '../../state/useNow';
import { ModelPicker } from './ModelPicker';

interface Props {
  id: string;
  listFor: ListFor;
  setting: 'llmModel' | 'openRouterModel' | 'openAiModel';
  title: string;
  note: string;
  /** The service's name, for "… isn't in OpenRouter's list anymore". */
  service: string;
}

/** A model chosen from the service's own list, with how fresh that list is. */
export function OnlineModelRow({ id, listFor, setting, title, note, service }: Props) {
  const t = useT();
  const value = useSetting(setting);
  const { list, loading, refresh } = useModelList(listFor);
  const choose = (model: string) => void setSetting(setting, model);
  // said, and offered, but never changed behind the user's back
  const gone = list !== null && !list.error && list.models.length > 0 && value !== '' && !list.models.some((m) => m.id === value);
  const replacement = gone ? list.models.find((m) => m.id === list.suggested[0]) : undefined;
  const deaf = list?.models.find((m) => m.id === value)?.wordHints === false;

  const notes = (
    <>
      {note}
      {deaf && <span className="list-status">{t.picker.noWordHints}</span>}
      <ListStatus list={list} loading={loading} refresh={refresh} />
      {gone && (
        <span className="row-hint model-gone">
          {t.picker.gone(value, service)}
          {replacement && <Button small label={t.picker.switchTo(shortName(replacement.name))} onClick={() => choose(replacement.id)} />}
        </span>
      )}
    </>
  );

  return (
    <Row id={id} title={title} note={notes}>
      <ModelPicker labelledBy={id} value={value} list={list} onChange={choose} />
    </Row>
  );
}

function ListStatus({ list, loading, refresh }: { list: ModelList | null; loading: boolean; refresh: () => void }) {
  const t = useT();
  const lang = useLang();
  const now = useNow();
  if (!list) return loading ? <span className="list-status">{t.picker.reading}</span> : null;
  if (list.error?.cause === 'noKey') return <span className="list-status">{t.picker.noKey}</span>;

  if (!list.error && list.fetchedAt === null) return null;

  // a list kept from before is still shown when the service can't be reached
  const at = (list.fetchedAt ?? 0) * 1000;
  const ago = timeAgo(at, lang, Math.max(now, at));
  let text = t.picker.updated(ago);
  if (list.error) text = t.picker.failed(reason(list.error, messageStrings(lang)), list.models.length > 0 ? ago : null);
  else if (now - at < 60_000) text = t.picker.justNow;

  return (
    <span className="list-status" role="status">
      {text}
      <span aria-hidden="true">·</span>
      <button type="button" className="text-btn" disabled={loading} onClick={refresh}>
        {loading ? t.picker.refreshing : t.picker.refresh}
      </button>
    </span>
  );
}
