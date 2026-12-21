import { ArrowRight } from 'lucide-react';
import type { Term } from '../../../shared/api';
import { Button } from '../../components/Button';
import { Section } from '../../components/Section';
import { useT } from '../../i18n';
import { useStore } from '../../state/store';
import { accept, dismiss, suggestions } from '../../state/suggestions';

/** Words the user corrected by hand, each with Keep and Dismiss. Hidden when there are none. */
export function Learned({ onKeep }: { onKeep: (terms: Term[]) => void }) {
  const t = useT();
  const list = useStore(suggestions);
  if (list.length === 0) return null;

  const keep = async (id: string) => {
    const terms = await accept(id);
    if (terms) onKeep(terms);
  };

  return (
    <Section title={t.dictionary.learned} pad>
      <p className="learned-lead">{t.dictionary.learnedLead}</p>
      <ul className="learned">
        {list.map((item) => (
          <li key={item.id}>
            <span className="learned-pair selectable">
              <s>{item.heard}</s>
              <ArrowRight aria-hidden="true" />
              <strong>{item.written}</strong>
              {item.times > 1 && <span className="learned-times">{t.dictionary.times(item.times)}</span>}
            </span>
            <Button small variant="quiet" label={t.dictionary.dismiss} onClick={() => dismiss(item.id)} />
            <Button small variant="primary" label={t.dictionary.keep} onClick={() => keep(item.id)} />
          </li>
        ))}
      </ul>
    </Section>
  );
}
