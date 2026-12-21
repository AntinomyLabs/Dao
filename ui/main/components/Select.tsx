import { ChevronDown } from 'lucide-react';
import type { SelectHTMLAttributes } from 'react';

export interface SelectOption<V extends string> {
  value: V;
  label: string;
}

interface Props<V extends string> extends Omit<SelectHTMLAttributes<HTMLSelectElement>, 'value' | 'onChange'> {
  value: V;
  options: SelectOption<V>[];
  onChange: (value: V) => void;
}

/** A native select in the window's style: the system's own menu, keyboard and all. */
export function Select<V extends string>({ options, onChange, ...rest }: Props<V>) {
  return (
    <span className="select">
      {/* the options are the only values the select can hold */}
      <select {...rest} onChange={(e) => onChange(e.target.value as V)}>
        {options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      <ChevronDown />
    </span>
  );
}
