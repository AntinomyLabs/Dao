import { checkRecognitionKey } from '../../../shared/api';
import { Button } from '../../components/Button';
import { Choice } from '../../components/Choice';
import { Row } from '../../components/Row';
import { Section, SectionHead } from '../../components/Section';
import { useT } from '../../i18n';
import { recognitionOptions } from '../../lib/options';
import { reloadModelList } from '../../state/modelLists';
import { setSetting, useSetting } from '../../state/settings';
import { KeyForm } from './KeyForm';
import { Models } from './Models';
import { OnlineModelRow } from './OnlineModelRow';
import { CheckLine, useCheck } from './useCheck';

/** Who recognizes speech, and what that one needs: nothing, a model on this computer, or a key. */
export function ProviderSetup() {
  const t = useT();
  const provider = useSetting('recognition');

  return (
    <>
      <SectionHead id="recognition-provider" title={t.recognition.provider} />
      <Choice
        name="recognition"
        look="cards-across"
        labelledBy="recognition-provider"
        value={provider}
        options={recognitionOptions(t)}
        onChange={(value) => setSetting('recognition', value)}
      />

      {provider === 'apple' && <AppleRecognizer />}

      {provider === 'local' && <Models />}

      {provider === 'openai' && (
        <Section title="OpenAI">
          {/* OpenAI shows its list only with a key, so a saved one may bring it */}
          <KeyForm name="openai" check={() => checkRecognitionKey('openai')} onSaved={() => reloadModelList('recognition')} />
          <OnlineModelRow
            id="openai-model"
            listFor="recognition"
            setting="openAiModel"
            title={t.recognition.model}
            note={t.recognition.modelNote('OpenAI')}
            service="OpenAI"
          />
        </Section>
      )}

      {provider === 'openrouter' && (
        <Section title="OpenRouter">
          <KeyForm name="openrouter" check={() => checkRecognitionKey('openrouter')} />
          <OnlineModelRow
            id="openrouter-model"
            listFor="recognition"
            setting="openRouterModel"
            title={t.recognition.model}
            note={t.recognition.modelNote('OpenRouter')}
            service="OpenRouter"
          />
        </Section>
      )}
    </>
  );
}

/** Nothing to set up. Check gets the system's model for the language spoken, which may download it. */
function AppleRecognizer() {
  const t = useT();
  const { checking, result, run } = useCheck(() => checkRecognitionKey('apple'));
  return (
    <Section title={t.recognition.apple}>
      <Row
        id="apple-ready"
        title={t.recognition.appleReady}
        note={
          <>
            {t.recognition.appleReadyNote}
            {result && <CheckLine result={result} />}
          </>
        }
      >
        <Button small label={checking ? t.keys.checking : t.keys.check} busy={checking} onClick={run} />
      </Row>
    </Section>
  );
}
