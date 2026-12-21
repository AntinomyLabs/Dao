import { LucideProvider } from 'lucide-react';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import '../shared/tokens.css';
import './styles/base.css';
import './styles/controls.css';
import './styles/fields.css';
import './styles/layout.css';
import { App } from './App';
import { boot } from './state/boot';

const root = createRoot(document.getElementById('root')!);

boot()
  .then(() =>
    root.render(
      <StrictMode>
        <LucideProvider size={16} strokeWidth={1.75}>
          <App />
        </LucideProvider>
      </StrictMode>,
    ),
  )
  .catch((error: unknown) => {
    // without settings there is nothing to show; say why instead of a blank window
    root.render(<pre className="boot-error">{String(error)}</pre>);
  });
