import { useState } from 'react';
import { KeyHint } from '../../components/KeyHint';
import { useT } from '../../i18n';
import { hotkeyName, isTap } from '../../lib/hotkey';
import { appInfo } from '../../state/app';
import { lastDictation } from '../../state/dictation';
import { useSetting } from '../../state/settings';
import { useStore } from '../../state/store';
import { StartButton } from '../home/StartButton';

/**
 * The first dictation. Text is never typed into 道's own windows, so what was said is shown
 * here instead, as soon as it is done.
 */
export function TryStep() {
  const t = useT();
  const hotkey = useSetting('hotkey');
  const key = hotkeyName(hotkey, appInfo().platform, t);
  const [openedAt] = useState(Date.now);
  const last = useStore(lastDictation);
  const said = last && last.at >= openedAt ? last.text : null;

  return (
    <div className="ob-try">
      <StartButton />
      <p className="ob-result-label">{t.onboarding.tryResult}</p>
      <p className={said ? 'ob-result selectable' : 'ob-result waiting'} aria-live="polite">
        {said ?? <KeyHint text={t.onboarding.tryWaiting[isTap(hotkey) ? 'tap' : 'combo']} keyName={key} />}
      </p>
    </div>
  );
}
