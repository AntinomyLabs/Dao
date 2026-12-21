import { CircleAlert, Info, X } from 'lucide-react';
import { useT } from '../i18n';
import { dismiss, notices } from '../state/notices';
import { useStore } from '../state/store';
import { IconButton } from './IconButton';

/** Toasts in the bottom right corner; errors stay a little longer. */
export function Notices() {
  const t = useT();
  const list = useStore(notices);
  return (
    <div className="notices" aria-live="polite">
      {list.map((notice) => (
        <div key={notice.id} className={`toast ${notice.kind}`} role={notice.kind === 'error' ? 'alert' : 'status'}>
          {notice.kind === 'error' ? <CircleAlert /> : <Info />}
          <p className="selectable">{notice.text}</p>
          <IconButton icon={X} label={t.common.dismiss} onClick={() => dismiss(notice.id)} />
        </div>
      ))}
    </div>
  );
}
