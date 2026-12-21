import { CornerDownLeft, Search } from 'lucide-react';
import { useCallback, useEffect, useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import type { CatalogModel, ModelList } from '../../../shared/api';
import { useT } from '../../i18n';
import { matcher } from '../../lib/models';
import { ModelOption } from './ModelOption';

/** Rows in "All models" at most: enough to browse, few enough to stay quick with 400 models. */
const SHOWN = 100;

interface Props {
  list: ModelList | null;
  value: string;
  onChoose: (model: string) => void;
}

/** A search field over the list: suggested first, then the rest newest first, then the text as typed. */
export function ModelSearch({ list, value, onChoose }: Props) {
  const t = useT();
  const id = useId();
  const box = useRef<HTMLDivElement>(null);
  const [query, setQuery] = useState('');
  const found = useMemo(() => search(list, query), [list, query]);
  const shown = [...found.suggested, ...found.all];
  const count = shown.length + (found.typed ? 1 : 0);
  const [active, setActive] = useState(() => Math.max(0, shown.findIndex((m) => m.id === value)));
  const at = Math.min(active, count - 1);
  const optionId = (index: number) => `${id}-${index}`;
  const hover = useCallback((index: number) => setActive(index), []);
  const unit = priceUnit(list, t.picker);

  useEffect(() => {
    box.current?.querySelector(`[data-index="${at}"]`)?.scrollIntoView({ block: 'nearest' });
  }, [at]);

  const choose = (index: number) => {
    // -1 when there is nothing to choose
    const pick = index < shown.length ? shown[index]?.id : found.typed;
    if (pick) onChoose(pick);
  };

  const keys = (e: KeyboardEvent) => {
    // meant for the input method: Return takes what was typed, the arrows go through its candidates
    if (e.nativeEvent.isComposing || e.keyCode === 229) return;
    const move = { ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8 }[e.key];
    if (move) setActive(Math.max(0, Math.min(count - 1, at + move)));
    else if (e.key === 'Enter') choose(at);
    else return;
    e.preventDefault();
  };

  const rows = (models: CatalogModel[], first: number) =>
    models.map((model, i) => (
      <ModelOption
        key={model.id}
        model={model}
        index={first + i}
        optionId={optionId(first + i)}
        active={first + i === at}
        chosen={model.id === value}
        note={model.family ? (t.picker.familyNotes[model.family] ?? model.note) : ''}
        onHover={hover}
        onChoose={onChoose}
      />
    ));

  return (
    <>
      <label className="with-icon picker-search">
        <Search />
        <input
          // React leaves the attribute out; the popover focuses the field that has it as it opens
          ref={(el) => el?.setAttribute('autofocus', '')}
          className="input"
          role="combobox"
          aria-expanded="true"
          aria-controls={`${id}-box`}
          aria-autocomplete="list"
          aria-activedescendant={count > 0 ? optionId(at) : undefined}
          aria-label={t.picker.search}
          placeholder={t.picker.search}
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setActive(0);
            box.current!.scrollTop = 0;
          }}
          onKeyDown={keys}
          spellCheck={false}
          autoComplete="off"
        />
      </label>
      {/* not a Tab stop: the arrow keys move through it from the search field */}
      <div ref={box} id={`${id}-box`} className="picker-list" role="listbox" aria-label={t.picker.all} tabIndex={-1}>
        {found.suggested.length > 0 && (
          <Group title={t.picker.suggested} aside={unit}>
            {rows(found.suggested, 0)}
          </Group>
        )}
        {found.all.length > 0 && (
          <Group title={t.picker.all} aside={found.suggested.length > 0 ? null : unit}>
            {rows(found.all, found.suggested.length)}
          </Group>
        )}
        {found.hidden > 0 && <p className="picker-more">{t.picker.more(found.hidden)}</p>}
        {found.typed && (
          <div
            id={optionId(shown.length)}
            role="option"
            aria-selected={at === shown.length}
            data-index={shown.length}
            data-active={at === shown.length || undefined}
            className="picker-option typed"
            onMouseDown={(e) => e.preventDefault()}
            onMouseMove={(e) => (e.movementX || e.movementY) && hover(shown.length)}
            onClick={() => onChoose(found.typed!)}
          >
            <CornerDownLeft />
            <span className="picker-title">{t.picker.use(found.typed)}</span>
          </div>
        )}
        {count === 0 && <p className="picker-more">{t.picker.empty}</p>}
      </div>
    </>
  );
}

function Group({ title, aside, children }: { title: string; aside: string | null; children: ReactNode }) {
  return (
    <div role="group" aria-label={title}>
      <div className="picker-group" aria-hidden="true">
        <span>{title}</span>
        {aside && <span>{aside}</span>}
      </div>
      {children}
    </div>
  );
}

/** The models matching `query`, the suggested ones apart and first, and the text as typed if it names none. */
function search(list: ModelList | null, query: string) {
  const models = list?.models ?? [];
  const match = matcher(query);
  const suggestedIds = new Set(list?.suggested);
  const suggested = (list?.suggested ?? []).flatMap((id) => models.find((m) => m.id === id && match(m)) ?? []);
  const rest = models.filter((m) => !suggestedIds.has(m.id) && match(m));
  const typed = query.trim();
  return {
    suggested,
    all: rest.slice(0, SHOWN),
    hidden: Math.max(0, rest.length - SHOWN),
    typed: typed && !models.some((m) => m.id === typed) ? typed : null,
  };
}

/** What the prices in a list are per: tokens for language models, minutes for speech. */
function priceUnit(list: ModelList | null, words: { perMillion: string; perMinute: string }) {
  if (list?.models.some((m) => m.pricePerMinute !== null)) return words.perMinute;
  if (list?.models.some((m) => m.priceIn !== null)) return words.perMillion;
  return null;
}
