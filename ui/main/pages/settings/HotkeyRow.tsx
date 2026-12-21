import { useEffect, useState } from 'react';
import { recordHotkey, stopRecordingHotkey } from '../../../shared/api';
import { Button } from '../../components/Button';
import { KeyHint } from '../../components/KeyHint';
import { Row } from '../../components/Row';
import { useT } from '../../i18n';
import { commandKeys, DEFAULT_HOTKEY, hotkeyCaps, hotkeyName } from '../../lib/hotkey';
import { appInfo } from '../../state/app';
import { setSetting, useSetting } from '../../state/settings';
import type { Strings } from '../../strings';

/** The dictation key as key caps; Change listens for the next keys pressed and takes them. */
export function HotkeyRow() {
  const t = useT();
  const hotkey = useSetting('hotkey');
  const platform = appInfo().platform;
  const [recording, setRecording] = useState(false);
  // why the keys just pressed can't be used, as the Rust side says it
  const [problem, setProblem] = useState<string | null>(null);

  const record = async () => {
    // Space or Return pressed while recording would otherwise click Change again
    (document.activeElement as HTMLElement | null)?.blur();
    setProblem(null);
    setRecording(true);
    try {
      const next = await recordHotkey();
      if (next) void setSetting('hotkey', next);
    } catch (reason) {
      setProblem(String(reason));
    } finally {
      setRecording(false);
    }
  };

  // On another page or in another app, the next keys pressed are not meant for this.
  useEffect(() => {
    if (!recording) return;
    const stop = () => void stopRecordingHotkey();
    addEventListener('blur', stop);
    return () => {
      removeEventListener('blur', stop);
      stop();
    };
  }, [recording]);

  const mac = platform === 'macos';
  const example = (key: string) => hotkeyName(key, platform, t);
  const note = (
    <>
      {t.hotkey.note(example(mac ? 'rightCmd' : 'rightCtrl'), example(mac ? 'Shift+Cmd+Space' : 'Ctrl+Opt+D'))}
      {problem && (
        <span className="row-hint" role="alert">
          {problemText(problem, t, commandKeys(platform))}
        </span>
      )}
      {/* macOS has its own use for a lone fn press, which would come along with each dictation */}
      {hotkey === 'fn' && mac && <span className="row-hint">{t.hotkey.fnHint}</span>}
    </>
  );

  return (
    <Row id="hotkey" title={t.hotkey.title} note={note}>
      {recording ? (
        <span className="hotkey-listening" aria-live="polite">
          <KeyHint text={t.hotkey.listening} keyName="Esc" />
        </span>
      ) : (
        <span className="hotkey-caps">
          {hotkeyCaps(hotkey, platform, t).map((cap, i) => (
            <kbd key={i} className="kbd">
              {cap}
            </kbd>
          ))}
        </span>
      )}
      {hotkey !== DEFAULT_HOTKEY && !recording && (
        <Button small variant="quiet" label={t.hotkey.reset} onClick={() => setSetting('hotkey', DEFAULT_HOTKEY)} />
      )}
      <Button small label={t.hotkey.change} busy={recording} onClick={record} />
    </Row>
  );
}

function problemText(reason: string, t: Strings, keys: string[]) {
  return reason === 'needsModifier' ? t.hotkey.needsModifier(keys) : (t.hotkey.problems[reason] ?? reason);
}
