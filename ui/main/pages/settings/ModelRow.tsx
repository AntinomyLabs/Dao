import { Check, Download } from 'lucide-react';
import type { CSSProperties } from 'react';
import { deleteModel, downloadModel, type LocalModel } from '../../../shared/api';
import { Button } from '../../components/Button';
import { ConfirmButton } from '../../components/ConfirmButton';
import { useT } from '../../i18n';
import { size } from '../../lib/format';
import { downloads, forget, markStarted } from '../../state/downloads';
import { notifyError } from '../../state/notices';
import { setSetting } from '../../state/settings';
import { useStore } from '../../state/store';

interface Props {
  model: LocalModel;
  chosen: boolean;
  onDeleted: () => void;
}

export function ModelRow({ model, chosen, onDeleted }: Props) {
  const t = useT();
  const progress = useStore(downloads, (all) => all[model.id]);
  const downloading = progress !== undefined && !progress.done && !progress.error;
  const share = progress?.total ? progress.received / progress.total : 0;
  const percent = Math.round(share * 100);
  // done before the list is read again
  const installed = model.installed || progress?.done === true;

  const download = () => {
    markStarted(model.id);
    downloadModel(model.id).catch(notifyError);
  };

  const remove = async () => {
    try {
      await deleteModel(model.id);
      forget(model.id);
      onDeleted();
    } catch (error) {
      notifyError(error);
    }
  };

  return (
    <div className="row model">
      <div className="row-text">
        <h3>
          {model.name}
          {chosen && (
            <span className="pill ok">
              <Check />
              {t.recognition.inUse}
            </span>
          )}
        </h3>
        <p>
          {model.languages} · <span className="num">{size(model.sizeMb)}</span>
        </p>
        <p className="model-note">{model.note}</p>
      </div>
      <div className="row-control">
        {downloading ? (
          <div className="model-progress" role="progressbar" aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100}>
            <span className="progress" style={{ '--p': share } as CSSProperties}>
              <i />
            </span>
            <span className="num">{percent}%</span>
          </div>
        ) : installed ? (
          <>
            {!chosen && <Button small label={t.recognition.use} onClick={() => setSetting('localModel', model.id)} />}
            <ConfirmButton small variant="quiet" label={t.common.delete} confirmLabel={t.recognition.deleteConfirm} onConfirm={remove} />
          </>
        ) : (
          <Button small variant="primary" icon={Download} label={t.recognition.download(size(model.sizeMb))} onClick={download} />
        )}
      </div>
    </div>
  );
}
