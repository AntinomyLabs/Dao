import { useEffect, useState } from 'react';
import { Button, type ButtonVariant } from './Button';

interface Props {
  label: string;
  /** Shown after the first click; a second click within a few seconds confirms. */
  confirmLabel: string;
  onConfirm: () => void;
  variant?: ButtonVariant;
  small?: boolean;
  disabled?: boolean;
}

/** For things that cannot be undone: the first click asks, the second does it. */
export function ConfirmButton({ label, confirmLabel, onConfirm, variant, small, disabled }: Props) {
  const [asking, setAsking] = useState(false);

  useEffect(() => {
    if (!asking) return;
    const timer = setTimeout(() => setAsking(false), 3000);
    return () => clearTimeout(timer);
  }, [asking]);

  const click = () => {
    if (asking) onConfirm();
    setAsking(!asking);
  };

  return (
    <Button
      variant={variant}
      small={small}
      danger={asking}
      label={asking ? confirmLabel : label}
      onClick={click}
      disabled={disabled}
    />
  );
}
