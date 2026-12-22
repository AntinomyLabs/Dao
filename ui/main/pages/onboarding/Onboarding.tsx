import { useState, type ComponentType } from 'react';
import { Button } from '../../components/Button';
import { Logo } from '../../components/Logo';
import { useT } from '../../i18n';
import { setSetting, useSetting } from '../../state/settings';
import { practising } from '../../state/walkthrough';
import type { Strings } from '../../strings';
import { ProviderSetup } from '../settings/ProviderSetup';
import { PermissionsStep } from './PermissionsStep';
import { RewriteStep } from './RewriteStep';
import { TryStep } from './TryStep';
import './onboarding.css';

/** The steps, in order. A new step is one entry here and its words in strings.ts. */
const STEPS: { id: keyof Strings['onboarding']['steps']; Body: ComponentType<StepProps> }[] = [
  { id: 'permissions', Body: PermissionsStep },
  { id: 'recognition', Body: ProviderSetup },
  { id: 'try', Body: TryStep },
  { id: 'rewrite', Body: RewriteStep },
];

export interface StepProps {
  /** Closes the walkthrough, for a step that sends the user somewhere else. */
  onLeave: () => void;
}

/**
 * The first-run walkthrough, a card over the dimmed window. Skipping or finishing it ends it for
 * good. With `practice`, only its last step, opened from Home.
 */
export function Onboarding({ practice }: { practice: boolean }) {
  const t = useT();
  const [index, setIndex] = useState(0);
  // without a key there is nothing to practise
  const canRewrite = useSetting('rewriteHotkey') !== null;
  const steps = STEPS.filter(({ id }) => (id === 'rewrite' ? canRewrite : !practice));
  const step = steps[index];
  const words = t.onboarding.steps[step.id];
  const last = index === steps.length - 1;
  const done = () => (practice ? practising.set(false) : void setSetting('onboarded', true));

  return (
    <div className="onboarding" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
      <div className="ob-card">
        <header className="ob-head">
          <span className="ob-brand" aria-hidden="true">
            <Logo size={20} />
            {practice ? t.hotkey.rewriteTitle : t.onboarding.welcome}
          </span>
          <Button variant="quiet" small label={practice ? t.common.dismiss : t.onboarding.skip} onClick={done} />
        </header>

        {/* keyed: each step rises in on its own */}
        <div className="ob-body flow" key={step.id}>
          <h1 id="onboarding-title" className="ob-title">
            {words.title}
          </h1>
          <p className="lead">{words.lead}</p>
          <step.Body onLeave={done} />
        </div>

        <footer className="ob-foot">
          {!practice && (
            <span className="ob-dots" role="img" aria-label={t.onboarding.step(index + 1, steps.length)}>
              {steps.map((s, i) => (
                <i key={s.id} data-on={i === index || undefined} />
              ))}
            </span>
          )}
          <span className="grow" />
          {index > 0 && <Button label={t.onboarding.back} onClick={() => setIndex(index - 1)} />}
          <Button variant="primary" label={practice ? t.onboarding.gotIt : last ? t.onboarding.done : t.onboarding.next} onClick={last ? done : () => setIndex(index + 1)} />
        </footer>
      </div>
    </div>
  );
}
