// The system permissions, one copy for every page. The Rust side reports a change as it happens
// (it watches while one is missing). A grant gets a short note: it is usually made in the system
// settings, away from this window, and the user should see that it worked.

import { getPermissions, on, requestPermission, type PermissionKind, type Permissions } from '../../shared/api';
import { strings } from '../i18n';
import { notify, notifyError } from './notices';
import { createStore } from './store';

export const permissions = createStore<Permissions | null>(null);

function apply(next: Permissions) {
  const before = permissions.get();
  if (before) {
    const t = strings().permission;
    for (const kind of Object.keys(next) as PermissionKind[]) {
      if (next[kind] === 'granted' && before[kind] !== 'granted') notify('info', t.nowAllowed(t.names[kind]));
    }
  }
  permissions.set(next);
}

export const refreshPermissions = () => getPermissions().then(apply, notifyError);

export function listenForPermissions() {
  on('permissions-changed', apply);
  // also on coming back to the front, in case an event was missed
  addEventListener('focus', refreshPermissions);
  return refreshPermissions();
}

export async function askFor(kind: PermissionKind) {
  try {
    await requestPermission(kind);
  } catch (error) {
    notifyError(error);
  }
  refreshPermissions();
}
