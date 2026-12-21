interface Props {
  checked: boolean;
  onChange: (checked: boolean) => void;
  /** Id of the element that names the switch. */
  labelledBy?: string;
  label?: string;
  disabled?: boolean;
}

/** An on/off switch: a round knob that springs across a rounded track. */
export function Toggle({ checked, onChange, labelledBy, label, disabled }: Props) {
  return (
    <button
      type="button"
      role="switch"
      className="switch"
      aria-checked={checked}
      aria-labelledby={labelledBy}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
    />
  );
}
