import { useT } from '../i18n';
import { hotkeyName } from '../lib/hotkey';
import { appInfo } from '../state/app';
import { dictation } from '../state/dictation';
import { useSetting } from '../state/settings';
import { useStore } from '../state/store';

/** The foot of the sidebar: what dictation is doing, and the key that starts it. */
export function SideStatus() {
  const t = useT();
  const phase = useStore(dictation, (state) => state.phase);
  const hotkey = hotkeyName(useSetting('hotkey'), appInfo().platform, t);
  return (
    <p className="side-status" data-phase={phase}>
      <i className="dot" />
      <span>
        {t.phase[phase]} <span className="dim">· {hotkey}</span>
      </span>
    </p>
  );
}
