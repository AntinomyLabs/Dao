import type { LucideIcon } from 'lucide-react';
import type { ButtonHTMLAttributes } from 'react';

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  icon: LucideIcon;
  /** Read out and shown as a tooltip, since there is no visible text. */
  label: string;
  danger?: boolean;
}

/** A round button with only an icon: copy, delete, close. */
export function IconButton({ icon: Icon, label, danger, className, type = 'button', ...rest }: Props) {
  const classes = ['icon-btn', danger && 'danger', className].filter(Boolean).join(' ');
  return (
    <button type={type} className={classes} aria-label={label} title={label} {...rest}>
      <Icon />
    </button>
  );
}
