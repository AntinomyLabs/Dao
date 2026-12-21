// The permissions for a page to show, and a way to ask for one. The copy lives in permissions.ts.

import type { PermissionKind, Permissions } from '../../shared/api';
import { askFor, permissions as store } from './permissions';
import { useStore } from './store';

export function usePermissions() {
  return { permissions: useStore(store), request: askFor };
}

/** The permissions this system asks for and that are not granted yet. */
export const missing = (permissions: Permissions | null): PermissionKind[] =>
  permissions
    ? (Object.keys(permissions) as PermissionKind[]).filter((kind) => permissions[kind] === 'denied' || permissions[kind] === 'notDetermined')
    : [];
