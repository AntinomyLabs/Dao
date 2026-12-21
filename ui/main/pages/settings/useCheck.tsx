// A "Check" button's state, and the line with its answer: for API keys and Apple's recognizer.

import { CircleCheck, CircleX } from 'lucide-react';
import { useState } from 'react';
import type { CheckResult } from '../../../shared/api';
import { messageStrings, reason } from '../../../shared/messages';
import { useLang, useT } from '../../i18n';

export function useCheck(check: () => Promise<CheckResult>) {
  const [checking, setChecking] = useState(false);
  const [result, setResult] = useState<CheckResult | null>(null);

  const run = async () => {
    setChecking(true);
    setResult(null);
    try {
      setResult(await check());
    } catch (error) {
      setResult({ ok: false, message: String(error), why: null });
    } finally {
      setChecking(false);
    }
  };

  return { checking, result, run, clear: () => setResult(null) };
}

export function CheckLine({ result }: { result: CheckResult }) {
  const t = useT();
  const words = messageStrings(useLang());
  const text = result.why ? reason(result.why, words) : result.message;
  return (
    <span className={result.ok ? 'check-line ok' : 'check-line bad'} role="status">
      {result.ok ? <CircleCheck /> : <CircleX />}
      {text || t.keys.works}
    </span>
  );
}
