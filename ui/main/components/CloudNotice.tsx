import { CloudUpload, HardDrive, ShieldCheck } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { useT } from '../i18n';
import { appInfo } from '../state/app';
import { answerOnline, useOnlineQuestion } from '../state/cloudNotice';
import { Button } from './Button';

/**
 * The note on online services, over everything else (the walkthrough too). A native modal
 * dialog: the rest of the window cannot be reached while it is open, and Escape cancels.
 */
export function CloudNotice() {
  const t = useT();
  const open = useOnlineQuestion();
  const dialog = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const d = dialog.current!;
    if (open && !d.open) d.showModal();
    else if (!open && d.open) d.close();
  }, [open]);

  const points = [
    { Icon: ShieldCheck, text: t.cloud.openSource },
    { Icon: CloudUpload, text: t.cloud.training },
    { Icon: HardDrive, text: t.cloud.stayLocal(appInfo().appleSpeech) },
  ];

  return (
    <dialog
      ref={dialog}
      className="cloud-notice"
      aria-labelledby="cloud-notice-title"
      onCancel={() => answerOnline(false)}
      // only the dim area around the card is the dialog itself
      onClick={(e) => e.target === e.currentTarget && answerOnline(false)}
    >
      <div className="cn-card">
        <h2 id="cloud-notice-title" className="cn-title">
          {t.cloud.title}
        </h2>
        <ul className="cn-points">
          {points.map(({ Icon, text }) => (
            <li key={text}>
              <Icon />
              <p>{text}</p>
            </li>
          ))}
        </ul>
        <footer className="cn-foot">
          <Button label={t.cloud.cancel} onClick={() => answerOnline(false)} />
          <Button variant="primary" label={t.cloud.accept} onClick={() => answerOnline(true)} />
        </footer>
      </div>
    </dialog>
  );
}
