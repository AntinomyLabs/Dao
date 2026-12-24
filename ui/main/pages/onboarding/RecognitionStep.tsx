import { Section } from '../../components/Section';
import { ProviderSetup } from '../settings/ProviderSetup';
import { SpokenLanguageRow } from '../settings/SpokenLanguageRow';

/** The language was guessed from the system's (state/spokenLanguage.ts), so it is shown here to be corrected. */
export function RecognitionStep() {
  return (
    <>
      <Section>
        <SpokenLanguageRow />
      </Section>
      <ProviderSetup />
    </>
  );
}
