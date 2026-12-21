import type { ComponentType } from 'react';
import { PageHeader } from '../../components/PageHeader';
import { Tabs } from '../../components/Tabs';
import { useT } from '../../i18n';
import { go, useTab } from '../../state/navigation';
import { Dictate } from './Dictate';
import { General } from './General';
import { Permissions } from './Permissions';
import { Recognition } from './Recognition';
import './settings.css';

/** The tabs, in order. A new tab is one entry here and its label in strings.ts. */
const PANELS = {
  general: General,
  recognition: Recognition,
  dictate: Dictate,
  permissions: Permissions,
} satisfies Record<string, ComponentType>;
type TabId = keyof typeof PANELS;
const TAB_IDS = Object.keys(PANELS) as TabId[];
const isTab = (id: string | null): id is TabId => id !== null && id in PANELS;

export function Settings() {
  const t = useT();
  const requested = useTab();
  const tab: TabId = isTab(requested) ? requested : 'general';
  const Panel = PANELS[tab];

  return (
    <>
      <PageHeader title={t.settings.title} />
      <div className="settings-tabs">
        <Tabs ids={TAB_IDS} labels={t.settings.tabs} value={tab} onChange={(id) => go('settings', id)} prefix="settings" />
      </div>
      {/* keyed: a new tab's sections rise in like a new page's */}
      <div key={tab} className="tab-panel flow" role="tabpanel" id="settings-panel" aria-labelledby={`settings-${tab}`}>
        <Panel />
      </div>
    </>
  );
}
