import { useEffect, useRef, useState } from 'react';
import type { Hotkey } from '../../../shared/api';
import { Button } from '../../components/Button';
import { KeyHint } from '../../components/KeyHint';
import { Row } from '../../components/Row';
import { useT } from '../../i18n';
import { commandKeys, DEFAULT_HOTKEY, defaultRewriteHotkey, hotkeyCaps, hotkeyName } from '../../lib/hotkey';
import { appInfo } from '../../state/app';
import { recordFor, recording as recordingNow, stopRecordingFor, type HotkeySetting } from '../../state/hotkeyRecording';
import { getSetting, setSetting, useSetting } from '../../state/settings';
import { useStore } from '../../state/store';
import type { Strings } from '../../strings';

export function DictationKeyRow() {
  const t = useT();
  const { platform } = appInfo();
  const example = (key: Hotkey) => hotkeyName(key, platform, t);
  const [tap, combo] = platform === 'macos' ? ['leftAlt', 'Shift+Cmd+Space'] : ['leftCtrl', 'Ctrl+Opt+D'];
  return (
    <HotkeyRow
      setting="hotkey"
      other="rewriteHotkey"
      title={t.hotkey.title}
      note={t.hotkey.note(example(tap), example(combo))}
      standard={DEFAULT_HOTKEY}
    />
  );
}

export function RewriteKeyRow() {
  const t = useT();
  return (
    <HotkeyRow
      setting="rewriteHotkey"
      other="hotkey"
      title={t.hotkey.rewriteTitle}
      note={t.hotkey.rewriteNote}
      standard={defaultRewriteHotkey(appInfo().platform)}
      canBeOff
    />
  );
}

interface Props {
  setting: HotkeySetting;
  /** The one whose key this one cannot have. */
  other: HotkeySetting;
  title: string;
  note: string;
  /** The key it has until changed, and that Reset brings back. */
  standard: Hotkey;
  canBeOff?: boolean;
}

/** A hotkey as key caps; Change listens for the next keys pressed and takes them. */
function HotkeyRow({ setting, other, title, note, standard, canBeOff }: Props) {
  const t = useT();
  const hotkey = useSetting(setting);
  const platform = appInfo().platform;
  const recording = useStore(recordingNow, (now) => now?.setting === setting);
  const focused = useRef<HTMLElement | null>(null);
  // why the keys just pressed can't be used, as the Rust side says it
  const [problem, setProblem] = useState<string | null>(null);

  const save = (next: Hotkey | null) => {
    const taken = next !== null && next === getSetting(other);
    setProblem(taken ? 'taken' : null);
    if (!taken) void setSetting(setting, next as Hotkey);
  };

  const record = async () => {
    // Space or Return pressed while recording would otherwise click Change again
    focused.current = document.activeElement as HTMLElement | null;
    focused.current?.blur();
    setProblem(null);
    try {
      const next = await recordFor(setting);
      if (next) save(next);
    } catch (reason) {
      setProblem(String(reason));
    }
  };

  // On another page or in another app, the next keys pressed are not meant for this.
  useEffect(() => {
    if (!recording) return;
    const stop = () => stopRecordingFor(setting);
    addEventListener('blur', stop);
    return () => {
      removeEventListener('blur', stop);
      stop();
      // back to Change for the keyboard and VoiceOver, unless the user has gone on to something else
      if (!recordingNow.get() && document.activeElement === document.body) focused.current?.focus();
    };
  }, [recording, setting]);

  const fullNote = (
    <>
      {note}
      {problem && (
        <span className="row-hint" role="alert">
          {problemText(problem, t, commandKeys(platform))}
        </span>
      )}
      {/* macOS has its own use for a lone fn press, which would come along with each dictation */}
      {hotkey === 'fn' && platform === 'macos' && <span className="row-hint">{t.hotkey.fnHint}</span>}
    </>
  );

  return (
    <Row id={setting} title={title} note={fullNote}>
      {recording ? (
        <span className="hotkey-listening" aria-live="polite">
          <KeyHint text={t.hotkey.listening} keyName="Esc" />
        </span>
      ) : (
        <span className="hotkey-caps">
          {hotkey === null
            ? t.hotkey.off
            : hotkeyCaps(hotkey, platform, t).map((cap, i) => (
                <kbd key={i} className="kbd">
                  {cap}
                </kbd>
              ))}
        </span>
      )}
      {!recording &&
        (canBeOff && hotkey !== null ? (
          <Button small variant="quiet" label={t.hotkey.turnOff} onClick={() => save(null)} />
        ) : (
          hotkey !== standard && <Button small variant="quiet" label={t.hotkey.reset} onClick={() => save(standard)} />
        ))}
      <Button small label={t.hotkey.change} busy={recording} onClick={record} />
    </Row>
  );
}

function problemText(reason: string, t: Strings, keys: string[]) {
  return reason === 'needsModifier' ? t.hotkey.needsModifier(keys) : (t.hotkey.problems[reason] ?? reason);
}
