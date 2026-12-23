import { useEffect, useState } from 'react';
import { getDefaultPrompt } from '../../../shared/api';
import { Button } from '../../components/Button';
import { Section } from '../../components/Section';
import { useT } from '../../i18n';
import { keepDraft, keptDraft } from '../../state/drafts';
import { notifyError } from '../../state/notices';
import { setSetting, useSetting } from '../../state/settings';
import { createStore, useStore } from '../../state/store';

/**
 * What is being written, kept until it is saved or cancelled: also while the user looks at another
 * page or closes the window. Null: nothing changed yet.
 */
const unsaved = createStore(keptDraft('dictatePrompt'));
unsaved.subscribe(() => keepDraft('dictatePrompt', unsaved.get()));

/** The instructions Dictate gives the language model: the built-in ones, or the user's own. */
export function PromptEditor() {
  const t = useT();
  const custom = useSetting('dictatePrompt');
  const [builtIn, setBuiltIn] = useState<string | null>(null);
  // without a draft the field shows what is in effect
  const draft = useStore(unsaved);

  useEffect(() => {
    getDefaultPrompt().then(setBuiltIn, notifyError);
  }, []);

  const inEffect = custom || builtIn || '';
  const text = draft ?? inEffect;
  // The built-in text, or none, is stored as '': an update to the built-in prompt then applies.
  const toStore = (value: string) => (value.trim() === builtIn?.trim() ? '' : value.trim());
  const changed = builtIn !== null && toStore(text) !== custom;

  const save = async (value: string) => {
    const written = unsaved.get();
    const isSaved = await setSetting('dictatePrompt', value);
    // not saved, or written on meanwhile: it is still a draft
    if (isSaved && unsaved.get() === written) unsaved.set(null);
  };

  return (
    <Section title={t.prompt.title} note={t.prompt.note} aside={custom ? t.prompt.custom : t.prompt.builtIn} pad className="prompt">
      <textarea
        className="textarea"
        rows={14}
        aria-label={t.prompt.label}
        spellCheck={false}
        value={text}
        disabled={builtIn === null}
        onChange={(e) => unsaved.set(e.target.value === inEffect ? null : e.target.value)}
      />
      <div className="btns prompt-actions">
        {custom && <Button variant="quiet" label={t.prompt.reset} onClick={() => save('')} />}
        {/* the draft outlives the window, so there has to be a way to drop it */}
        {changed && <Button variant="quiet" label={t.common.cancel} onClick={() => unsaved.set(null)} />}
        <Button variant="primary" label={t.common.save} disabled={!changed} onClick={() => save(toStore(text))} />
      </div>
    </Section>
  );
}
