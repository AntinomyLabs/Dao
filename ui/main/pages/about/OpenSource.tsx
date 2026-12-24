import { lazy, Suspense, useState } from 'react';
import { Button } from '../../components/Button';
import { Row } from '../../components/Row';
import { Section } from '../../components/Section';
import { useT } from '../../i18n';

// the texts are long and seldom read: they load when asked for
const Licenses = lazy(() => import('./Licenses'));

/** Dao's own license and those of the projects it is built from, which have to come with it. */
export function OpenSource() {
  const t = useT();
  const [shown, setShown] = useState(false);
  return (
    <Section title={t.about.openSource}>
      <Row id="licenses" title={t.about.licenses} note={t.about.licensesNote}>
        <Button label={shown ? t.about.hideLicenses : t.about.showLicenses} aria-expanded={shown} onClick={() => setShown(!shown)} />
      </Row>
      {shown && (
        <Suspense>
          <Licenses />
        </Suspense>
      )}
    </Section>
  );
}
