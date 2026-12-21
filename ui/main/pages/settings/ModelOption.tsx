import { Check } from 'lucide-react';
import { memo } from 'react';
import type { CatalogModel } from '../../../shared/api';
import { useT } from '../../i18n';
import { isFree, price, shortName } from '../../lib/models';

interface Props {
  model: CatalogModel;
  index: number;
  optionId: string;
  /** Under the pointer or picked out with the arrow keys. */
  active: boolean;
  /** The model in use. */
  chosen: boolean;
  note: string;
  onHover: (index: number) => void;
  onChoose: (model: string) => void;
}

/** One model: its name and id, a note on suggested ones, and its price. Memo: hovering re-renders only two. */
export const ModelOption = memo(function ModelOption({ model, index, optionId, active, chosen, note, onHover, onChoose }: Props) {
  const t = useT();
  const name = model.name !== model.id ? shortName(model.name) : null;
  const cost = isFree(model) ? t.picker.free : price(model);

  return (
    <div
      id={optionId}
      role="option"
      aria-selected={active}
      data-index={index}
      data-active={active || undefined}
      className="picker-option"
      // a click leaves the focus in the search field
      onMouseDown={(e) => e.preventDefault()}
      // a list scrolled by the arrow keys moves under a still pointer: only real moves count
      onMouseMove={(e) => (e.movementX || e.movementY) && onHover(index)}
      onClick={() => onChoose(model.id)}
    >
      {chosen ? <Check className="picker-check" /> : <span />}
      <span className="picker-text">
        <span className="picker-title">
          <span className={name ? 'picker-name' : 'picker-name mono'}>{name ?? model.id}</span>
          {model.noTraining && (
            <span className="pill picker-badge" title={t.picker.noTrainingNote}>
              {t.picker.noTraining}
            </span>
          )}
          {model.wordHints && (
            <span className="pill picker-badge" title={t.picker.wordHintsNote}>
              {t.picker.wordHints}
            </span>
          )}
        </span>
        {name && <span className="picker-id">{model.id}</span>}
        {note && <span className="picker-note">{note}</span>}
      </span>
      {cost && <span className="picker-price num">{cost}</span>}
    </div>
  );
});
