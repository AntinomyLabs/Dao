import { Check } from 'lucide-react';
import { Section } from '../../components/Section';
import { useT } from '../../i18n';
import { appInfo } from '../../state/app';
import { OpenSource } from './OpenSource';
import './about.css';

const PLATFORM_NAMES = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

export function About() {
  const t = useT();
  const { version, platform } = appInfo();
  const facts: [string, string][] = [
    [t.about.version, version],
    [t.about.platform, PLATFORM_NAMES[platform]],
    [t.about.meaning, t.about.meaningText],
  ];

  return (
    <>
      <header className="about-hero">
        {/* the dot wall draws 道 in this box */}
        <div className="glyph-box" data-field="glyph" aria-hidden="true" />
        <h1 className="page-title">{t.about.title}</h1>
        <p className="lead">{t.about.tagline}</p>
      </header>

      <Section title={t.about.details}>
        <dl className="facts list">
          {facts.map(([name, value]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd className="selectable">{value}</dd>
            </div>
          ))}
        </dl>
      </Section>

      <Section title={t.about.privacy}>
        <ul className="points">
          {t.about.privacyPoints.map((point) => (
            <li key={point}>
              <Check />
              {point}
            </li>
          ))}
        </ul>
      </Section>

      <OpenSource />
    </>
  );
}
