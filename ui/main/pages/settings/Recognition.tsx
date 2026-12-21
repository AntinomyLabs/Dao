import { OnlinePaused } from '../../components/OnlinePaused';
import { Section } from '../../components/Section';
import { SettingToggle } from '../../components/SettingToggle';
import { useT } from '../../i18n';
import { ProviderSetup } from './ProviderSetup';

export function Recognition() {
  const t = useT();
  return (
    <>
      <OnlinePaused />
      <ProviderSetup />
      <Section title={t.recognition.wordsTitle}>
        <SettingToggle name="useWindowWords" title={t.recognition.windowWords} note={t.recognition.windowWordsNote} />
      </Section>
    </>
  );
}
