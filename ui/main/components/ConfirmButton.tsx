import { useEffect, useState, type MouseEvent } from 'react';
import { Button, type ButtonVariant } from './Button';

interface Props {
  label: string;
  /** Shown after the first click; a second click confirms. */
  confirmLabel: string;
  onConfirm: () => void;
  variant?: ButtonVariant;
  small?: boolean;
  disabled?: boolean;
}

/**
 * For things that cannot be undone: the first click asks, the second does it. The question goes
 * away after a few seconds; asked by keyboard or VoiceOver, where the second click may take
 * longer, it stays until the focus leaves the button.
 */
export function ConfirmButton({ label, confirmLabel, onConfirm, variant, small, disabled }: Props) {
  const [asking, setAsking] = useState(false);
  const [byPointer, setByPointer] = useState(true);

  useEffect(() => {
    if (!asking || !byPointer) return;
    const timer = setTimeout(() => setAsking(false), 5000);
    return () => clearTimeout(timer);
  }, [asking, byPointer]);

  const click = (e: MouseEvent<HTMLButtonElement>) => {
    if (asking) onConfirm();
    setAsking(!asking);
    // a click made by the keyboard or VoiceOver counts no presses of a mouse button
    setByPointer(e.detail > 0);
    // VoiceOver can click without moving the focus, which then has to be there to leave
    if (e.detail === 0) e.currentTarget.focus();
  };

  return (
    <Button
      variant={variant}
      small={small}
      danger={asking}
      label={asking ? confirmLabel : label}
      onClick={click}
      onBlur={() => setAsking(false)}
      disabled={disabled}
    />
  );
}
