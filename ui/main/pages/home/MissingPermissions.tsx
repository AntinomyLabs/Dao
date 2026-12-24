import { TriangleAlert } from 'lucide-react';
import { Button } from '../../components/Button';
import { useLocale, useT } from '../../i18n';
import { go } from '../../state/navigation';
import { missing, usePermissions } from '../../state/usePermissions';

/** A note on Home when the system still has to allow something dictation needs. */
export function MissingPermissions() {
  const t = useT();
  const locale = useLocale();
  const kinds = missing(usePermissions().permissions);
  if (kinds.length === 0) return null;
  // "Accessibility and Input Monitoring", "辅助功能和输入监控"
  const names = new Intl.ListFormat(locale).format(kinds.map((kind) => t.permission.names[kind]));
  return (
    <div className="banner warn home-banner" role="status">
      <TriangleAlert />
      <p>{t.home.missing(names)}</p>
      <Button small variant="primary" label={t.home.fix} onClick={() => go('settings', 'permissions')} />
    </div>
  );
}
