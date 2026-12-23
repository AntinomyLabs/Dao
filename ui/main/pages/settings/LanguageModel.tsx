import { checkLanguageModel } from '../../../shared/api';
import { Row } from '../../components/Row';
import { Section } from '../../components/Section';
import { Select } from '../../components/Select';
import { SettingText } from '../../components/SettingText';
import { useT } from '../../i18n';
import { llmService, llmServices } from '../../state/llmServices';
import { reloadModelList } from '../../state/modelLists';
import { setSetting, useSetting, useSettings } from '../../state/settings';
import { KeyForm } from './KeyForm';
import { OnlineModelRow } from './OnlineModelRow';

const TIMEOUTS = [4, 6, 8, 10, 12, 15, 20, 30];

/** The service that Dictate and the rewrite key send text to; `forRewrites`: only the latter uses it now. */
export function LanguageModel({ forRewrites = false }: { forRewrites?: boolean }) {
  const t = useT();
  const provider = useSetting('llmProvider');
  const timeout = useSetting('llmTimeoutSeconds');
  const service = llmService(provider);
  // the services describe themselves in English; Chinese has its own words for them
  const words = t.llm.services;
  const local = provider === 'local';
  const custom = provider === 'custom';
  const noAddress = useSettings((s) => s.llmBaseUrl.trim() === '') && custom;
  const timeouts = TIMEOUTS.includes(timeout) ? TIMEOUTS : [...TIMEOUTS, timeout].sort((a, b) => a - b);

  return (
    <Section
      title={forRewrites ? t.llm.forRewrites : t.llm.title}
      note={forRewrites ? t.llm.forRewritesLead : t.llm.lead}
      className="llm"
    >
      <Row id="llm-provider" title={t.llm.provider} note={words[provider]?.note ?? service?.note}>
        <Select
          aria-labelledby="llm-provider"
          value={provider}
          options={llmServices().map((s) => ({ value: s.id, label: words[s.id]?.name ?? s.name }))}
          onChange={(value) => setSetting('llmProvider', value)}
        />
      </Row>
      {(local || custom) && (
        <Row id="llm-base-url" title={t.llm.baseUrl} note={local ? t.llm.localAddresses : t.llm.baseUrlNote}>
          <SettingText
            name="llmBaseUrl"
            saveOnLeave
            aria-labelledby="llm-base-url"
            className="input wide mono"
            placeholder={local ? 'http://localhost:11434/v1' : 'https://…/v1'}
          />
        </Row>
      )}
      <OnlineModelRow
        id="llm-model"
        listFor="languageModel"
        setting="llmModel"
        title={t.llm.model}
        note={local ? t.llm.localModel : custom ? t.llm.customModel : t.llm.modelNote}
        service={words[provider]?.name ?? service?.name ?? provider}
      />
      {/* a rewrite has a time limit of its own */}
      {!forRewrites && (
        <Row id="llm-timeout" title={t.llm.timeout} note={t.llm.timeoutNote}>
          <Select
            aria-labelledby="llm-timeout"
            value={String(timeout)}
            options={timeouts.map((s) => ({ value: String(s), label: t.llm.seconds(s) }))}
            onChange={(value) => setSetting('llmTimeoutSeconds', Number(value))}
          />
        </Row>
      )}
      {/* keyed: another service starts without the last one's check result */}
      <KeyForm
        key={provider}
        name="llm"
        check={checkLanguageModel}
        optional={service?.needsKey === false}
        disabled={noAddress}
        note={provider === 'openrouter' ? t.llm.openrouterKey : noAddress ? t.llm.addressFirst : undefined}
        // a list shown only with a key may be there now
        onSaved={() => reloadModelList('languageModel')}
      />
    </Section>
  );
}
