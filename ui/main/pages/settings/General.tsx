import { Choice } from '../../components/Choice';
import { Row } from '../../components/Row';
import { Section } from '../../components/Section';
import { SettingToggle } from '../../components/SettingToggle';
import { setLang, useLang, useT } from '../../i18n';
import { UI_LANG_OPTIONS } from '../../lib/options';
import { DictationKeyRow, RewriteKeyRow } from './HotkeyRow';
import { MicrophoneRow } from './MicrophoneRow';
import { SpokenLanguageRow } from './SpokenLanguageRow';

export function General() {
  const t = useT();
  const lang = useLang();

  return (
    <>
      <Section title={t.general.languages}>
        <Row id="ui-lang" title={t.general.interfaceLanguage} note={t.general.interfaceLanguageNote}>
          <Choice
            name="ui-lang"
            labelledBy="ui-lang"
            value={lang}
            options={UI_LANG_OPTIONS}
            onChange={setLang}
          />
        </Row>
        <SpokenLanguageRow />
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
