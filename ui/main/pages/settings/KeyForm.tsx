import { Check, Trash2 } from 'lucide-react';
import { useEffect, useState, type FormEvent } from 'react';
import { getKeyStatus, setKey, type CheckResult, type KeyName } from '../../../shared/api';
import { Button } from '../../components/Button';
import { IconButton } from '../../components/IconButton';
import { useT } from '../../i18n';
import { notifyError } from '../../state/notices';
import { CheckLine, useCheck } from './useCheck';

interface Props {
  name: KeyName;
  /** Asks the service whether the saved key (and settings) work. */
  check: () => Promise<CheckResult>;
  /** A line under the field, e.g. where a missing key is taken from instead. */
  note?: string;
  /** The service may work without one, e.g. a model on this computer. */
  optional?: boolean;
  /** After a key was saved or deleted. */
  onSaved?: () => void;
}

/** An API key: paste, save to the system keychain, check. The saved key never comes back to the window. */
export function KeyForm({ name, check, note, optional, onSaved }: Props) {
  const t = useT();
  const [saved, setSaved] = useState<boolean | null>(null);
  const [draft, setDraft] = useState('');
  const checker = useCheck(check);

  useEffect(() => {
    getKeyStatus().then((status) => setSaved(status[name]), notifyError);
  }, [name]);

  const store = async (value: string) => {
    try {
      await setKey(name, value);
      setSaved(value !== '');
      setDraft('');
      checker.clear();
      onSaved?.();
    } catch (error) {
      notifyError(error);
    }
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (draft.trim()) void store(draft.trim());
  };

  return (
    <form className="key-form" onSubmit={submit}>
      <div className="key-head">
        <label htmlFor={`key-${name}`}>
          {t.keys.title}
          {optional && <span className="key-optional"> · {t.keys.optional}</span>}
        </label>
        {saved !== null && (
          <span className={saved ? 'pill ok' : 'pill'}>
            {saved && <Check />}
            {saved ? t.keys.saved : t.keys.none}
          </span>
        )}
      </div>
      <div className="key-input">
        <input
          id={`key-${name}`}
          className="input"
          type="password"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          placeholder={saved ? t.keys.replace : t.keys.paste}
          autoComplete="off"
          spellCheck={false}
        />
        <Button type="submit" variant="primary" label={t.common.save} disabled={!draft.trim()} />
        <Button
          label={checker.checking ? t.keys.checking : t.keys.check}
          busy={checker.checking}
          onClick={checker.run}
          disabled={!saved && !optional}
        />
        {saved && <IconButton icon={Trash2} danger label={t.common.delete} onClick={() => store('')} />}
      </div>
      {note && <p className="key-note">{note}</p>}
      {checker.result && <CheckLine result={checker.result} />}
    </form>
  );
}
