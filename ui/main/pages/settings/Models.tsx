import { CircleAlert } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import { listModels, type LocalModel } from '../../../shared/api';
import { Section } from '../../components/Section';
import { useT } from '../../i18n';
import { downloads, takeOver } from '../../state/downloads';
import { notifyError } from '../../state/notices';
import { useSetting } from '../../state/settings';
import { useStore } from '../../state/store';
import { ModelRow } from './ModelRow';

/** The on-device models: which are here, which one is used, and downloads in progress. */
export function Models() {
  const t = useT();
  const chosen = useSetting('localModel');
  const [models, setModels] = useState<LocalModel[] | null>(null);
  // a number, so this re-renders only when another download finishes, not on every progress event
  const finished = useStore(downloads, (all) => Object.values(all).filter((d) => d.done).length);

  const refresh = useCallback(() => {
    listModels().then((list) => {
      takeOver(list);
      setModels(list);
    }, notifyError);
  }, []);

  // read again on arrival and whenever a download finishes
  useEffect(refresh, [refresh, finished]);

  if (!models) return null;
  const chosenMissing = models.some((m) => m.id === chosen && !m.installed);

  return (
    <Section title={t.recognition.models}>
      {chosenMissing && (
        <p className="card-warning" role="status">
          <CircleAlert />
          {t.recognition.chosenMissing}
        </p>
      )}
      {models.map((model) => (
        <ModelRow key={model.id} model={model} chosen={model.id === chosen} onDeleted={refresh} />
      ))}
    </Section>
  );
}
