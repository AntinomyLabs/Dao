import { Check, Copy } from 'lucide-react';
import { useEffect, useState } from 'react';
import { useT } from '../i18n';
import { copyText } from '../lib/clipboard';
import { notify } from '../state/notices';
import { Button } from './Button';

interface Props {
  text: string;
  /** What is copied, e.g. "Copy original"; defaults to "Copy". */
  label?: string;
  /** A round icon button instead of a labelled pill. */
  iconOnly?: boolean;
}

/** Copies text and shows a check for a moment. */
export function CopyButton({ text, label, iconOnly }: Props) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  const name = copied ? t.common.copied : (label ?? t.common.copy);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1400);
    return () => clearTimeout(timer);
  }, [copied]);

  const copy = async () => {
    if (await copyText(text)) setCopied(true);
    else notify('error', t.common.copyFailed);
  };

  if (!iconOnly) return <Button small icon={copied ? Check : Copy} label={name} onClick={copy} />;
  const Icon = copied ? Check : Copy;
  return (
    <button type="button" className="icon-btn" data-done={copied || undefined} aria-label={name} title={name} onClick={copy}>
      <Icon />
    </button>
  );
}
