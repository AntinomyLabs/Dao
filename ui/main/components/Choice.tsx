import { Check } from 'lucide-react';
import { useThumb } from './useThumb';

export interface ChoiceOption<V extends string> {
  value: V;
  label: string;
  /** One line under the label; shown only by the card layout. */
  note?: string;
}

interface Props<V extends string> {
  /** Groups the radios; unique per window. */
  name: string;
  value: V;
  options: ChoiceOption<V>[];
  onChange: (value: V) => void;
  labelledBy?: string;
  /** A segmented pill, or cards with a note each (stacked, or side by side). */
  look?: 'segments' | 'cards' | 'cards-across';
}

/** One of several. Native radios underneath, so arrow keys and screen readers work as usual. */
export function Choice<V extends string>({ look = 'segments', ...props }: Props<V>) {
  return look === 'segments' ? <Segments {...props} /> : <Cards {...props} across={look === 'cards-across'} />;
}

type Inner<V extends string> = Omit<Props<V>, 'look'>;

function Segments<V extends string>({ name, value, options, onChange, labelledBy }: Inner<V>) {
  const group = useThumb<HTMLDivElement>(value);
  return (
    <div ref={group} className="seg" role="radiogroup" aria-labelledby={labelledBy}>
      <span className="thumb" />
      {options.map((option) => (
        <label key={option.value} data-on={option.value === value}>
          <input type="radio" name={name} checked={option.value === value} onChange={() => onChange(option.value)} />
          {option.label}
        </label>
      ))}
    </div>
  );
}

function Cards<V extends string>({ name, value, options, onChange, labelledBy, across }: Inner<V> & { across: boolean }) {
  return (
    <div className={across ? 'options across flow' : 'options flow'} role="radiogroup" aria-labelledby={labelledBy}>
      {options.map((option) => (
        <label key={option.value} className="option">
          <input type="radio" name={name} checked={option.value === value} onChange={() => onChange(option.value)} />
          <span className="option-check">
            <Check />
          </span>
          <b>{option.label}</b>
          {option.note && <span className="option-note">{option.note}</span>}
        </label>
      ))}
    </div>
  );
}
