import { useEffect } from 'react';
import { CloudNotice } from './components/CloudNotice';
import { Notices } from './components/Notices';
import { Field } from './gfx/Field';
import { Sidebar } from './components/Sidebar';
import { PAGES } from './pages';
import { Onboarding } from './pages/onboarding/Onboarding';
import { go, PAGE_IDS, usePage } from './state/navigation';
import { useSetting } from './state/settings';
import { useStore } from './state/store';
import { practising } from './state/walkthrough';

export function App() {
  const page = usePage();
  const onboarded = useSetting('onboarded');
  const alone = useStore(practising);
  const walkthrough = !onboarded || alone;
  const Page = PAGES[page];
  useShortcuts();

  return (
    <>
      <Field />
      {/* macOS: the window is dragged by this strip, which leaves room for its buttons */}
      <div className="titlebar" data-tauri-drag-region />
      <div className="app" inert={walkthrough}>
        <Sidebar />
        {/* keyed by page: a new page starts at the top */}
        <main className="page" key={page}>
          <Page />
        </main>
      </div>
      {walkthrough && <Onboarding practice={onboarded} />}
      <Notices />
      <CloudNotice />
    </>
  );
}

/** ⌘1…⌘6 (Ctrl elsewhere) open the pages in sidebar order; ⌘, opens Settings. */
function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
      const index = Number(e.key) - 1;
      if (index >= 0 && index < PAGE_IDS.length) go(PAGE_IDS[index]);
      else if (e.key === ',') go('settings');
      else return;
      e.preventDefault();
    };
    addEventListener('keydown', onKey);
    return () => removeEventListener('keydown', onKey);
  }, []);
}
