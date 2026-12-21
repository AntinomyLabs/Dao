import { CopyButton } from '../../components/CopyButton';
import { Section } from '../../components/Section';
import { useLang, useT } from '../../i18n';
import { timeAgo } from '../../lib/format';
import { lastDictation } from '../../state/dictation';
import { useNow } from '../../state/useNow';
import { useStore } from '../../state/store';

export function LastDictation() {
  const t = useT();
  const lang = useLang();
  const now = useNow();
  const item = useStore(lastDictation);
  // a dictation newer than the last tick of `now` is "now", not "in 1 minute"
  const when = item && [item.app, timeAgo(item.at, lang, Math.max(now, item.at))].filter(Boolean).join(' · ');

  return (
    <Section title={t.home.last} aside={when} pad>
      {item ? (
        <div className="last">
          <p className="last-text selectable">{item.text}</p>
          <CopyButton text={item.text} iconOnly />
        </div>
      ) : (
        <p className="last-empty">{t.home.lastEmpty}</p>
      )}
    </Section>
  );
}
