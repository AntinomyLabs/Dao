import { useState, type ComponentType } from 'react';
import { Button } from '../../components/Button';
import { Logo } from '../../components/Logo';
import { useT } from '../../i18n';
import { setSetting } from '../../state/settings';
import type { Strings } from '../../strings';
import { ProviderSetup } from '../settings/ProviderSetup';
import { PermissionsStep } from './PermissionsStep';
import { TryStep } from './TryStep';
import './onboarding.css';

/** The steps, in order. A new step is one entry here and its words in strings.ts. */
const STEPS: { id: keyof Strings['onboarding']['steps']; Body: ComponentType }[] = [
  { id: 'permissions', Body: PermissionsStep },
  { id: 'recognition', Body: ProviderSetup },
  { id: 'try', Body: TryStep },
];

/** The first-run walkthrough, a card over the dimmed window. Skipping or finishing it ends it for good. */
export function Onboarding() {
  const t = useT();
  const [index, setIndex] = useState(0);
  const step = STEPS[index];
  const words = t.onboarding.steps[step.id];
  const last = index === STEPS.length - 1;
  const done = () => setSetting('onboarded', true);

  return (
    <div className="onboarding" role="dialog" aria-modal="true" aria-labelledby="onboarding-title">
      <div className="ob-card">
        <header className="ob-head">
          <span className="ob-brand" aria-hidden="true">
            <Logo size={20} />
            {t.onboarding.welcome}
          </span>
          <Button variant="quiet" small label={t.onboarding.skip} onClick={done} />
        </header>

        {/* keyed: each step rises in on its own */}
        <div className="ob-body flow" key={step.id}>
          <h1 id="onboarding-title" className="ob-title">
            {words.title}
          </h1>
          <p className="lead">{words.lead}</p>
          <step.Body />
        </div>

        <footer className="ob-foot">
          <span className="ob-dots" role="img" aria-label={t.onboarding.step(index + 1, STEPS.length)}>
            {STEPS.map((s, i) => (
              <i key={s.id} data-on={i === index || undefined} />
            ))}
          </span>
          <span className="grow" />
          {index > 0 && <Button label={t.onboarding.back} onClick={() => setIndex(index - 1)} />}
          <Button variant="primary" label={last ? t.onboarding.done : t.onboarding.next} onClick={last ? done : () => setIndex(index + 1)} />
        </footer>
      </div>
    </div>
  );
}
