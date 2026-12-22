import { Button } from '../../components/Button';
import { KeyHint } from '../../components/KeyHint';
import { useT } from '../../i18n';
import { hotkeyName, isTap } from '../../lib/hotkey';
import { appInfo } from '../../state/app';
import { dictation } from '../../state/dictation';
import { useSetting } from '../../state/settings';
import { useStore } from '../../state/store';
import { practising } from '../../state/walkthrough';
import { StartButton } from './StartButton';

/** The top of Home: a line that follows the dictation, how to start, and the big round button. */
export function Hero() {
  const t = useT();
  const phase = useStore(dictation, (state) => state.phase);
  const rewrites = useStore(dictation, (state) => state.rewrites);
  const dictationKey = useSetting('hotkey');
  const rewriteKey = useSetting('rewriteHotkey');
  // either ends any recording; name the one that began it
  const hotkey = (rewrites && rewriteKey) || dictationKey;
  const { platform } = appInfo();
  const key = hotkeyName(hotkey, platform, t);
  const kind = isTap(hotkey) ? 'tap' : 'combo';
  const hint = phase === 'idle' ? t.home.hintIdle[kind] : phase === 'recording' ? t.home.hintRecording[kind] : null;

  return (
    <section className="hero">
      <div aria-live="polite">
        {/* keyed: each new line fades in */}
        <h1 key={phase} className="hero-title">
          {t.home.hero[phase]}
        </h1>
        <p className="hero-hint">{hint ? <KeyHint text={hint} keyName={key} /> : t.home.hintWorking}</p>
        {rewriteKey && (
          // keeps its place meanwhile, so that the button does not jump
          <p className="hero-hint" style={{ visibility: phase === 'idle' ? 'visible' : 'hidden' }}>
            <KeyHint text={t.home.hintRewrite} keyName={hotkeyName(rewriteKey, platform, t)} />
            <Button small variant="quiet" className="hero-try" label={t.home.tryRewrite} onClick={() => practising.set(true)} />
          </p>
        )}
      </div>
      <div className="hero-stage">
        <StartButton ring />
      </div>
    </section>
  );
}
