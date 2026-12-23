import { Choice } from '../../components/Choice';
import { Row } from '../../components/Row';
import { Section } from '../../components/Section';
import { Select } from '../../components/Select';
import { SettingToggle } from '../../components/SettingToggle';
import { setLang, useLang, useT } from '../../i18n';
import { LANGUAGES } from '../../lib/options';
import { setSetting, useSetting } from '../../state/settings';
import { DictationKeyRow, RewriteKeyRow } from './HotkeyRow';
import { MicrophoneRow } from './MicrophoneRow';

export function General() {
  const t = useT();
  const lang = useLang();
  const language = useSetting('language');

  return (
    <>
      <Section title={t.general.languages}>
        <Row id="ui-lang" title={t.general.interfaceLanguage} note={t.general.interfaceLanguageNote}>
          <Choice
            name="ui-lang"
            labelledBy="ui-lang"
            value={lang}
            options={[
              { value: 'en', label: 'English' },
              { value: 'zh', label: '中文' },
            ]}
            onChange={setLang}
          />
        </Row>
        <Row id="dictation-lang" title={t.general.dictationLanguage} note={t.general.dictationLanguageNote}>
          <Select aria-labelledby="dictation-lang" value={language} options={LANGUAGES} onChange={(v) => setSetting('language', v)} />
        </Row>
      </Section>

      <Section title={t.general.input}>
        <DictationKeyRow />
        <RewriteKeyRow />
        <MicrophoneRow />
        <SettingToggle name="muteWhileSpeaking" title={t.general.mute} note={t.general.muteNote} />
      </Section>

      <Section title={t.general.behaviour}>
        <SettingToggle name="launchAtLogin" title={t.general.launchAtLogin} note={t.general.launchAtLoginNote} />
        <SettingToggle name="saveHistory" title={t.general.saveHistory} note={t.general.saveHistoryNote} />
        <SettingToggle name="keepClipboardWithoutTarget" title={t.general.keepClipboard} note={t.general.keepClipboardNote} />
      </Section>
    </>
  );
}
