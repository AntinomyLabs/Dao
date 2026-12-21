import { usePermissions } from '../../state/usePermissions';
import { PermissionList } from '../settings/PermissionList';

export function PermissionsStep() {
  const { permissions, request } = usePermissions();
  return <PermissionList permissions={permissions} onRequest={request} />;
}
