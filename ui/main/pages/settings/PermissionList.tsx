import { Check, ShieldCheck } from 'lucide-react';
import type { PermissionKind, Permissions, PermissionState } from '../../../shared/api';
import { Button } from '../../components/Button';
import { CopyButton } from '../../components/CopyButton';
import { Row } from '../../components/Row';
import { useT } from '../../i18n';
import { appInfo } from '../../state/app';

const PILL: Record<PermissionState, string> = {
  granted: 'pill ok',
  denied: 'pill bad',
  notDetermined: 'pill warn',
  notNeeded: 'pill',
};

interface Props {
  permissions: Permissions | null;
  onRequest: (kind: PermissionKind) => void;
}

/**
 * A card with one row per permission this system asks for; the rest are left out. Where it has
 * nothing to ask with (Linux), one more row has the command that grants all of them.
 */
export function PermissionList({ permissions, onRequest }: Props) {
  const t = useT();
  if (!permissions) return null;
  const kinds = (Object.keys(permissions) as PermissionKind[]).filter((kind) => permissions[kind] !== 'notNeeded');
  if (kinds.length === 0) {
    return (
      <p className="card empty">
        <ShieldCheck />
        {t.permission.noneNeeded}
      </p>
    );
  }

  const command = appInfo().permissionCommand;
  const isMissing = kinds.some((kind) => permissions[kind] !== 'granted');

  return (
    <div className="card list">
      {kinds.map((kind) => {
        const state = permissions[kind];
        // macOS ties the grant to the app's signature: after an update the switch can look on
        // while the system still says no, until the old entry is removed and added again
        const stale = kind === 'accessibility' && state === 'denied' && appInfo().platform === 'macos';
        const note = stale ? (
          <>
            {t.permission.notes[kind]}
            <span className="row-hint">{t.permission.staleHint}</span>
          </>
        ) : (
          t.permission.notes[kind]
        );
        return (
          <Row key={kind} id={`permission-${kind}`} title={t.permission.names[kind]} note={note}>
            <span className={PILL[state]}>
              {state === 'granted' && <Check />}
              {t.permission.states[state]}
            </span>
            {state !== 'granted' && !command && (
              <Button
                small
                variant={state === 'notDetermined' ? 'primary' : 'secondary'}
                label={state === 'denied' ? t.permission.openSettings : t.permission.allow}
                onClick={() => onRequest(kind)}
              />
            )}
          </Row>
        );
      })}
      {command && isMissing && (
        <Row
          id="permission-command"
          title={t.permission.byHand}
          note={
            <>
              {t.permission.byHandNote}
              <code className="command selectable">{command}</code>
            </>
          }
        >
          <CopyButton text={command} label={t.permission.copyCommand} />
        </Row>
      )}
    </div>
  );
}
