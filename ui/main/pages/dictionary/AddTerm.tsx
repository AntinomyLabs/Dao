import { Plus } from 'lucide-react';
import { useState, type FormEvent } from 'react';
import { Button } from '../../components/Button';
import { useT } from '../../i18n';

/** The field for a new word. Enter adds it. */
export function AddTerm({ onAdd }: { onAdd: (text: string) => Promise<boolean> }) {
  const t = useT();
  const [draft, setDraft] = useState('');
  const text = draft.trim();

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (text && (await onAdd(text))) setDraft('');
  };

  return (
    <form className="add-term" onSubmit={submit}>
      <input
        className="input"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        placeholder={t.dictionary.placeholder}
        aria-label={t.dictionary.newWord}
        spellCheck={false}
        autoComplete="off"
        maxLength={80}
      />
      <Button type="submit" variant="primary" icon={Plus} label={t.dictionary.add} disabled={!text} />
    </form>
  );
}
