import { LoaderCircle, type LucideIcon } from 'lucide-react';
import type { ButtonHTMLAttributes } from 'react';

export type ButtonVariant = 'primary' | 'secondary' | 'quiet';

interface Props extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, 'children'> {
  label: string;
  icon?: LucideIcon;
  variant?: ButtonVariant;
  small?: boolean;
  /** Tinted red: the second click of something that cannot be undone. */
  danger?: boolean;
  /** Working on it: a turning loader in place of the icon, and no second click. */
  busy?: boolean;
}

/** A pill button: light for the main action, a soft surface for the rest, text only when quiet. */
export function Button({ label, icon: Icon, variant = 'secondary', small, danger, busy, className, disabled, type = 'button', ...rest }: Props) {
  const classes = ['btn', variant !== 'secondary' && variant, small && 'small', danger && 'danger', className];
  return (
    <button type={type} className={classes.filter(Boolean).join(' ')} disabled={disabled || busy} aria-busy={busy || undefined} {...rest}>
      {busy ? <LoaderCircle className="spin" /> : Icon && <Icon />}
      {label}
    </button>
  );
}
