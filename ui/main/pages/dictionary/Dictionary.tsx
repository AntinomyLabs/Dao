import { AudioLines, PenLine, Sparkles, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import { addTerm, getDictionary, removeTerm, type Term } from '../../../shared/api';
import { PageHeader } from '../../components/PageHeader';
import { Section } from '../../components/Section';
import { useT } from '../../i18n';
import { notify, notifyError } from '../../state/notices';
import { AddTerm } from './AddTerm';
import { Learned } from './Learned';
import './dictionary.css';

// one icon per line of the explanation, in the order of t.dictionary.how
const HOW_ICONS = [Sparkles, AudioLines, PenLine];

export function Dictionary() {
  const t = useT();
  const [terms, setTerms] = useState<Term[] | null>(null);

  useEffect(() => {
    getDictionary().then(setTerms, notifyError);
  }, []);

  /** Returns whether the word was added, so the field knows to clear. */
  const add = async (text: string) => {
    if (terms?.some((term) => term.text === text)) {
      notify('info', t.dictionary.exists(text));
      return false;
    }
    try {
      const term = await addTerm(text);
      // a word that was there in another case is respelled, not added
      setTerms((list) => {
        const terms = list ?? [];
        return terms.some((t) => t.id === term.id) ? terms.map((t) => (t.id === term.id ? term : t)) : [...terms, term];
      });
      return true;
    } catch (error) {
      notifyError(error);
      return false;
    }
  };

  const remove = async (id: string) => {
    try {
      await removeTerm(id);
      setTerms((list) => list && list.filter((term) => term.id !== id));
    } catch (error) {
      notifyError(error);
    }
  };

  return (
    <>
      <PageHeader title={t.dictionary.title} lead={t.dictionary.lead} />
      <Section pad className="how">
        {t.dictionary.how.map((line, i) => {
          const Icon = HOW_ICONS[i];
          return (
            <p key={line}>
              <span className="how-icon">
                <Icon />
              </span>
              {line}
            </p>
          );
        })}
      </Section>

      <Learned onKeep={setTerms} />

      <Section title={t.dictionary.words} aside={terms?.length} pad>
        <AddTerm onAdd={add} />
        {terms?.length === 0 && <p className="terms-empty">{t.dictionary.empty}</p>}
        {!!terms?.length && (
          <ul className="terms">
            {terms.map((term) => (
              <li key={term.id} className="term">
                <span className="selectable">{term.text}</span>
                {term.heard.length > 0 && <span className="term-heard">{t.dictionary.heardAs(term.heard.join(', '))}</span>}
                <button type="button" aria-label={t.dictionary.remove(term.text)} title={t.dictionary.remove(term.text)} onClick={() => remove(term.id)}>
                  <X />
                </button>
              </li>
            ))}
          </ul>
        )}
      </Section>
    </>
  );
}
