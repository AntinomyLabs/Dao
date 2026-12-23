import { useState } from 'react';
import { Button } from '../../components/Button';
import { Choice } from '../../components/Choice';
import { OnlinePaused } from '../../components/OnlinePaused';
import { Row } from '../../components/Row';
import { Section, SectionHead } from '../../components/Section';
import { SettingToggle } from '../../components/SettingToggle';
import { useT } from '../../i18n';
import { afterRecognitionOptions } from '../../lib/options';
import { setSetting, useSetting } from '../../state/settings';
import { LanguageModel } from './LanguageModel';
import { PromptEditor } from './PromptEditor';

/** Everything about the language model shows only once it is used: with "As spoken" there is nothing to set. */
export function Dictate() {
  const t = useT();
  const after = useSetting('afterRecognition');
  const rewrites = useSetting('rewriteHotkey') !== null;
  const [settingUp, setSettingUp] = useState(false);
  const cleansUp = after === 'dictate';
  const forRewrites = !cleansUp && rewrites;

  return (
    <>
      <OnlinePaused rewrites={cleansUp || (forRewrites && settingUp)} />
      <SectionHead id="after-title" title={t.after.title} />
      <Choice
        name="after"
        look="cards"
        labelledBy="after-title"
        value={after}
        options={afterRecognitionOptions(t)}
        onChange={(value) => setSetting('afterRecognition', value)}
      />

      {cleansUp && (
        <>
          <Section title={t.dictate.contextTitle} note={t.dictate.contextLead}>
            <SettingToggle name="matchAppTone" title={t.dictate.matchTone} note={t.dictate.matchToneNote} />
            <SettingToggle name="shareCursorText" title={t.dictate.shareCursor} note={t.dictate.shareCursorNote} />
            <SettingToggle name="shareWindowText" title={t.dictate.shareWindow} note={t.dictate.shareWindowNote} />
          </Section>
          <PromptEditor />
          <LanguageModel />
        </>
      )}

      {/* The rewrite key needs the language model too, so with "As spoken" one line still leads there. */}
      {forRewrites && !settingUp && (
        <Section title={t.llm.rewriting}>
          <Row id="llm-for-rewrites" title={t.llm.title} note={t.llm.forRewritesNote}>
            <Button small label={t.llm.setUp} aria-describedby="llm-for-rewrites" onClick={() => setSettingUp(true)} />
          </Row>
        </Section>
      )}
      {forRewrites && settingUp && <LanguageModel forRewrites />}
    </>
  );
}
