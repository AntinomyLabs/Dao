import { Row } from '../../components/Row';
import { Select } from '../../components/Select';
import { useT } from '../../i18n';
import { LANGUAGES } from '../../lib/options';
import { setSetting, useSetting } from '../../state/settings';

/** The language dictated in, in Settings and in the walkthrough. */
export function SpokenLanguageRow() {
  const t = useT();
  const language = useSetting('language');
  return (
    <Row id="dictation-lang" title={t.general.dictationLanguage} note={t.general.dictationLanguageNote}>
      <Select aria-labelledby="dictation-lang" value={language} options={LANGUAGES} onChange={(v) => setSetting('language', v)} />
    </Row>
  );
}
