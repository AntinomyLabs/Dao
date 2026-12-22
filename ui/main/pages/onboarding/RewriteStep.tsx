import { useEffect, useState } from 'react';
import { getKeyStatus, practiseRewrite, type HistoryItem } from '../../../shared/api';
import { Button } from '../../components/Button';
import { KeyHint } from '../../components/KeyHint';
import { useT } from '../../i18n';
import { hotkeyName } from '../../lib/hotkey';
import { appInfo } from '../../state/app';
import { dictation, lastDictation } from '../../state/dictation';
import { llmService } from '../../state/llmServices';
import { go } from '../../state/navigation';
import { rewritesOnline } from '../../state/online';
import { useSetting, useSettings, whenSaved } from '../../state/settings';
import { useStore } from '../../state/store';
import { missing, usePermissions } from '../../state/usePermissions';
import { PermissionList } from '../settings/PermissionList';
import type { StepProps } from './Onboarding';

/**
 * Changing text by saying how, tried on a sample. It is shown as if the user had selected it, and
 * the rewrite key works on it for real; each result can be changed again. The dictation key is the
 * likely slip, so pressing that is answered too.
 */
export function RewriteStep({ onLeave }: StepProps) {
  const t = useT();
  const words = t.onboarding.rewrite;
  const { platform } = appInfo();
  const key = hotkeyName(useSetting('rewriteHotkey')!, platform, t);
  const dictationKey = hotkeyName(useSetting('hotkey'), platform, t);
  const { phase, rewrites } = useStore(dictation);

  const [openedAt] = useState(Date.now);
  const [before] = useState(lastDictation.get);
  const last = useStore(lastDictation);
  const latest = last && last.at >= openedAt ? last : null;
  const [changed, setChanged] = useState<string | null>(null);
  useEffect(() => {
    if (latest && isPractice(latest)) setChanged(latest.text);
  }, [latest]);
  // Home shows what was said for real
  useEffect(
    () => () => {
      const shown = lastDictation.get();
      if (shown && isPractice(shown)) lastDictation.set(before);
    },
    [before],
  );
  const text = changed ?? words.sample;
  useEffect(() => void practiseRewrite(text), [text]);
  useEffect(() => () => void practiseRewrite(null), []);

  const recording = phase === 'recording';
  // which key began it is only told while recording
  const [wasRewrite, setWasRewrite] = useState(true);
  useEffect(() => {
    if (recording) setWasRewrite(rewrites);
  }, [recording, rewrites]);
  const isDictation = recording ? !rewrites : !wasRewrite;
  const wrongKey = phase === 'idle' ? latest?.original === null : isDictation;
  const now = phase === 'idle' || wrongKey ? 1 : recording ? 2 : 3;

  const { permissions, request } = usePermissions();
  const needsModel = useNeedsModel();
  if (missing(permissions).length > 0) {
    return (
      <div className="ob-rewrite">
        <p>{words.needsPermission}</p>
        <PermissionList permissions={permissions} onRequest={request} />
      </div>
    );
  }
  if (needsModel) {
    return (
      <div className="ob-setup">
        <p>{words.needsModel}</p>
        <Button
          label={words.setUp}
          onClick={() => {
            onLeave();
            go('settings', 'dictate');
          }}
        />
      </div>
    );
  }
  return (
    <div className="ob-rewrite">
      {/* keyed: the new text comes in over the old */}
      <p className="ob-result" key={text}>
        <mark>{text}</mark>
      </p>
      <ol className="ob-steps">
        {words.steps.map((line, i) => (
          <li key={i} data-now={i === now || undefined}>
            <span className="num">{i + 1}</span>
            <p>{line.includes('{key}') ? <KeyHint text={line} keyName={key} /> : line}</p>
          </li>
        ))}
      </ol>
      <p className="ob-say" role="status" data-warn={wrongKey || undefined}>
        {wrongKey ? words.wrongKey(dictationKey, key) : changed && phase === 'idle' ? words.worked(platform === 'macos' ? '⌘Z' : 'Ctrl+Z') : ''}
      </p>
    </div>
  );
}

/** What became of the sample: a rewrite in another app has that app's name with it. */
const isPractice = (item: HistoryItem) => item.original !== null && item.app === null;

/** No language model is ready: no key for the service, or the note on online services not read. */
function useNeedsModel() {
  const provider = useSetting('llmProvider');
  const isPaused = useSettings((s) => rewritesOnline(s) && !s.cloudNoticeAccepted);
  const [hasKey, setHasKey] = useState(true);
  useEffect(() => void whenSaved().then(getKeyStatus).then((keys) => setHasKey(keys.llm !== 'none')), []);
  return isPaused || (!hasKey && llmService(provider)?.needsKey === true);
}
