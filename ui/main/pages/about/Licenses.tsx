import { ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { components, texts, type Component } from 'virtual:licenses';
import own from '../../../../LICENSE?raw';
import { useT } from '../../i18n';
import { appInfo } from '../../state/app';

type Entry = Omit<Component, 'texts'> & { texts: string[] };

/** One line per project, Dao first; a click opens its license. */
export default function Licenses() {
  const t = useT();
  const dao: Entry = { name: 'Dao', version: appInfo().version, license: 'Apache-2.0', url: null, texts: [own] };
  return (
    <ul className="licenses" aria-labelledby="licenses">
      <License entry={dao} />
      {components.map((c) => (
        <License key={`${c.name} ${c.version}`} entry={{ ...c, texts: c.texts.map((i) => texts[i]) }} />
      ))}
      <li className="licenses-count">{t.about.licensesCount(components.length)}</li>
    </ul>
  );
}

function License({ entry }: { entry: Entry }) {
  const [open, setOpen] = useState(false);
  return (
    <li>
      <button type="button" className="license-head" aria-expanded={open} onClick={() => setOpen(!open)}>
        <b>{entry.name}</b>
        <span className="num">{entry.version}</span>
        <span className="license-id">{entry.license}</span>
        <ChevronDown />
      </button>
      {open && (
        <div className="license-text selectable">
          {entry.url && <p>{entry.url}</p>}
          {entry.texts.map((text, i) => (
            <pre key={i}>{text}</pre>
          ))}
        </div>
      )}
    </li>
  );
}
