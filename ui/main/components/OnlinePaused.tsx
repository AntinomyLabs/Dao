import { CloudOff } from 'lucide-react';
import { useT } from '../i18n';
import { confirmOnline } from '../state/cloudNotice';
import { isOnline, rewritesOnline } from '../state/online';
import { setSetting, useSettings } from '../state/settings';
import { Button } from './Button';

async function read() {
  if (await confirmOnline()) await setSetting('cloudNoticeAccepted', true);
}

/**
 * Settings saved before the note on online services existed can be online without it read; the
 * Rust side then sends nothing. This says so, and opens the note. With `rewrites`, also when only
 * a rewrite would go online: said where the language model is set up, and nowhere else.
 */
export function OnlinePaused({ className = '', rewrites = false }: { className?: string; rewrites?: boolean }) {
  const t = useT();
  const paused = useSettings((s) => (isOnline(s) || (rewrites && rewritesOnline(s))) && !s.cloudNoticeAccepted);
  if (!paused) return null;
  return (
    <div className={`banner warn ${className}`} role="status">
      <CloudOff />
      <p>{t.cloud.paused}</p>
      <Button small variant="primary" label={t.cloud.read} onClick={read} />
    </div>
  );
}
