import { OnlinePaused } from '../../components/OnlinePaused';
import { Hero } from './Hero';
import { LastDictation } from './LastDictation';
import { MissingPermissions } from './MissingPermissions';
import { QuickSettings } from './QuickSettings';
import { Stats } from './Stats';
import './home.css';

export function Home() {
  return (
    <>
      <Hero />
      <Stats />
      <MissingPermissions />
      <OnlinePaused className="home-banner" />
      <LastDictation />
      <QuickSettings />
    </>
  );
}
