import { LoaderCircle, Mic, Square } from 'lucide-react';
import { toggleDictation } from '../../../shared/api';
import { useT } from '../../i18n';
import { dictation } from '../../state/dictation';
import { notifyError } from '../../state/notices';
import { useStore } from '../../state/store';

/**
 * The round button that starts and stops a dictation, as the hotkey does; it waits while the
 * text is being made. With `ring`, the dot wall draws its ensō around it.
 */
export function StartButton({ ring }: { ring?: boolean }) {
  const t = useT();
  const phase = useStore(dictation, (state) => state.phase);
  const recording = phase === 'recording';
  const working = !recording && phase !== 'idle';
  const label = recording ? t.home.stop : working ? t.home.working : t.home.start;

  return (
    <button
      type="button"
      className="start"
      data-phase={phase}
      data-field={ring ? 'ring' : undefined}
      disabled={working}
      aria-pressed={recording}
      aria-label={label}
      title={label}
      onClick={() => toggleDictation().catch(notifyError)}
    >
      {recording ? <Square /> : working ? <LoaderCircle className="spin" /> : <Mic />}
    </button>
  );
}
