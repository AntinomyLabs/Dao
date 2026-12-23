import { Choice } from '../../components/Choice';
import { Row } from '../../components/Row';
import { Section } from '../../components/Section';
import { SettingToggle } from '../../components/SettingToggle';
import { useT } from '../../i18n';
import { afterRecognitionOptions } from '../../lib/options';
import { setSetting, useSetting } from '../../state/settings';

/** The settings most often changed between dictations. */
export function QuickSettings() {
  const t = useT();
  const after = useSetting('afterRecognition');
  const options = afterRecognitionOptions(t);
  return (
    <Section title={t.home.quick}>
      <Row id="home-after" title={t.after.title} note={options.find((o) => o.value === after)?.note}>
        <Choice
          name="home-after"
          labelledBy="home-after"
          value={after}
          options={options}
          onChange={(value) => setSetting('afterRecognition', value)}
        />
      </Row>
      {/* says what the language model may see, so only with one at work */}
      {after === 'dictate' && (
        <SettingToggle name="shareWindowText" title={t.dictate.shareWindow} note={t.dictate.shareWindowNote} />
      )}
    </Section>
  );
}
