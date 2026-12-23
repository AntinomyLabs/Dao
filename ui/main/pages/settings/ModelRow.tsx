import { Check, Download, X } from 'lucide-react';
import type { CSSProperties } from 'react';
import { cancelDownload, deleteModel, downloadModel, type LocalModel } from '../../../shared/api';
import { Button } from '../../components/Button';
import { ConfirmButton } from '../../components/ConfirmButton';
import { IconButton } from '../../components/IconButton';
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
  // the models describe themselves in English; Chinese has its own words for them
  const words = t.recognition.modelWords[model.id];
  const progress = useStore(downloads, (all) => all[model.id]);
  const downloading = progress !== undefined && !progress.done && !progress.error;
  // unknown until the first event
  const share = progress?.total ? progress.received / progress.total : null;
  const percent = share === null ? undefined : Math.round(share * 100);
  // done before the list is read again; a failed download is over as well, with an error
  const installed = model.installed || (progress?.done === true && !progress.error);

  const download = () => {
    markStarted(model.id);
    downloadModel(model.id).catch((error) => {
      forget(model.id);
      notifyError(error);
    });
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
          {words?.languages ?? model.languages} · <span className="num">{size(model.sizeMb)}</span>
        </p>
        <p className="model-note">{words?.note ?? model.note}</p>
      </div>
      <div className="row-control">
        {downloading ? (
          <div className="model-progress">
            <span
              className="progress"
              role="progressbar"
              aria-label={t.recognition.downloading(model.name)}
              aria-valuenow={percent}
              aria-valuemin={0}
              aria-valuemax={100}
              style={{ '--p': share ?? 0 } as CSSProperties}
            >
              <i />
            </span>
            <span className="num" aria-hidden="true">
              {percent === undefined ? '…' : `${percent}%`}
            </span>
            <IconButton icon={X} label={t.common.cancel} onClick={() => cancelDownload(model.id).catch(notifyError)} />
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
