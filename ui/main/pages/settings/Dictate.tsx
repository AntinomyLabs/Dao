import { Choice } from '../../components/Choice';
import { OnlinePaused } from '../../components/OnlinePaused';
import { Section, SectionHead } from '../../components/Section';
import { SettingToggle } from '../../components/SettingToggle';
import { useT } from '../../i18n';
import { afterRecognitionOptions } from '../../lib/options';
import { setSetting, useSetting } from '../../state/settings';
import { LanguageModel } from './LanguageModel';
import { PromptEditor } from './PromptEditor';

export function Dictate() {
  const t = useT();
  const after = useSetting('afterRecognition');

  return (
    <>
      <OnlinePaused rewrites />
      <SectionHead id="after-title" title={t.after.title} />
      <Choice
        name="after"
        look="cards"
        labelledBy="after-title"
        value={after}
        options={afterRecognitionOptions(t)}
        onChange={(value) => setSetting('afterRecognition', value)}
      />

      <Section title={t.dictate.contextTitle} note={t.dictate.contextLead}>
        <SettingToggle name="matchAppTone" title={t.dictate.matchTone} note={t.dictate.matchToneNote} />
        <SettingToggle name="shareCursorText" title={t.dictate.shareCursor} note={t.dictate.shareCursorNote} />
        <SettingToggle name="shareWindowText" title={t.dictate.shareWindow} note={t.dictate.shareWindowNote} />
      </Section>

      {after === 'dictate' && <PromptEditor />}
      <LanguageModel />
    </>
  );
}
