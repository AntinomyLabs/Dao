import { Logo } from './Logo';
import { BookOpen, Clock, House, Info, Settings, type LucideIcon } from 'lucide-react';
import { useT } from '../i18n';
import { go, usePage, type PageId } from '../state/navigation';
import { useStore } from '../state/store';
import { suggestions } from '../state/suggestions';
import { LangToggle } from './LangToggle';
import { SideStatus } from './SideStatus';

const MAIN: [PageId, LucideIcon][] = [
  ['home', House],
  ['history', Clock],
  ['dictionary', BookOpen],
];
// settings sit at the bottom, out of the way of the pages used every day
const BOTTOM: [PageId, LucideIcon][] = [
  ['settings', Settings],
  ['about', Info],
];

export function Sidebar() {
  const t = useT();
  const page = usePage();
  const waiting = useStore(suggestions, (list) => list.length);
  const link = ([id, Icon]: [PageId, LucideIcon]) => (
    <li key={id}>
      <button type="button" aria-current={page === id ? 'page' : undefined} onClick={() => go(id)}>
        <Icon />
        {t.nav[id]}
        {id === 'dictionary' && waiting > 0 && (
          <span className="nav-count" aria-label={t.dictionary.waiting(waiting)}>
            {waiting}
          </span>
        )}
      </button>
    </li>
  );

  return (
    <aside className="side">
      <div className="brand" aria-hidden="true">
        <Logo size={24} />
        <span className="brand-word">Dao</span>
      </div>
      <nav className="side-nav" aria-label={t.nav.label}>
        <ul>{MAIN.map(link)}</ul>
        <ul className="bottom">{BOTTOM.map(link)}</ul>
      </nav>
      <div className="side-foot">
        <SideStatus />
        <LangToggle />
      </div>
    </aside>
  );
}
