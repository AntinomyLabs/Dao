import { SectionHead } from '../../components/Section';
import { useT } from '../../i18n';
import { usePermissions } from '../../state/usePermissions';
import { PermissionList } from './PermissionList';

export function Permissions() {
  const t = useT();
  const { permissions, request } = usePermissions();
  return (
    <>
      <SectionHead title={t.permission.title} note={t.permission.lead} />
      <PermissionList permissions={permissions} onRequest={request} />
    </>
  );
}
