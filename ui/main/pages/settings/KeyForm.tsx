import { Check } from 'lucide-react';
import { useEffect, useState, type FormEvent } from 'react';
import { getKeyStatus, setKey, type CheckResult, type KeyName, type KeyStatus } from '../../../shared/api';
import { Button } from '../../components/Button';
import { ConfirmButton } from '../../components/ConfirmButton';
import { useT } from '../../i18n';
import { notifyError } from '../../state/notices';
import { useSetting, whenSaved } from '../../state/settings';
import { CheckLine, useCheck } from './useCheck';

interface Props {
  name: KeyName;
  /** Asks the service whether the saved key (and settings) work. */
  check: () => Promise<CheckResult>;
  /** A line under the field, e.g. where a missing key is taken from instead. */
  note?: string;
  /** The service may work without one, e.g. a model on this computer. */
  optional?: boolean;
  /** There is nothing to have a key for yet: Custom before its address is typed. */
  disabled?: boolean;
  /** After a key was saved or deleted. */
  onSaved?: () => void;
}

/** An API key: paste, save to the system keychain, check. The saved key never comes back to the window. */
export function KeyForm({ name, check, note, optional, disabled = false, onSaved }: Props) {
  const t = useT();
  const [status, setStatus] = useState<KeyStatus | null>(null);
  const saved = status !== null && status !== 'none';
  const [draft, setDraft] = useState('');
  const checker = useCheck(check);
  const address = useSetting('llmBaseUrl');

  // which key is used depends on the service chosen and its address, so a change of those has to
  // be saved first
  const readStatus = () => whenSaved().then(getKeyStatus).then((all) => setStatus(all[name]), notifyError);
  useEffect(() => {
    void readStatus();
    checker.clear(); // it was about the last address
  }, [name, address]);

  const store = async (value: string) => {
    try {
      await whenSaved(); // it is kept for the address set now
      await setKey(name, value);
      await readStatus();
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
        {status !== null && (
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
          disabled={disabled}
          onChange={(e) => setDraft(e.target.value)}
          placeholder={saved ? t.keys.replace : t.keys.paste}
          autoComplete="off"
          spellCheck={false}
        />
        <Button type="submit" variant="primary" label={t.common.save} disabled={disabled || !draft.trim()} />
        <Button
          label={checker.checking ? t.keys.checking : t.keys.check}
          busy={checker.checking}
          onClick={checker.run}
          // Check asks about the saved key, not the one being typed
          disabled={disabled || (!saved && !optional) || draft.trim() !== ''}
        />
        {status === 'own' && (
          <ConfirmButton variant="quiet" label={t.common.delete} confirmLabel={t.recognition.deleteConfirm} onConfirm={() => store('')} />
        )}
      </div>
      {note && <p className="key-note">{note}</p>}
      {checker.result && <CheckLine result={checker.result} />}
    </form>
  );
}
