// Where audio and text go. Until the note on online services is accepted the Rust side sends
// nothing online; these say when the window should show that note first.

import type { Settings } from '../../shared/api';
import { llmService } from './llmServices';

/** This computer or the local network, as cloud::llm::is_on_this_network decides. */
export function isOnThisNetwork(url: string): boolean {
  let host: string;
  try {
    host = new URL(url.trim()).hostname.replace(/^\[|\]$/g, '');
  } catch {
    return false;
  }
  if (host === 'localhost' || host.endsWith('.local')) return true;
  // URL writes every IPv4 address as four numbers
  if (/^[\d.]+$/.test(host)) {
    const [a, b] = host.split('.').map(Number);
    return a === 127 || a === 10 || (a === 192 && b === 168) || (a === 172 && b >= 16 && b <= 31) || (a === 169 && b === 254);
  }
  // IPv6: loopback and unique local addresses (fc00::/7)
  return host === '::1' || /^f[cd][\da-f]{2}:/i.test(host);
}

const recognitionOnline = (s: Settings) => s.recognition === 'openai' || s.recognition === 'openrouter';
// an empty address (Custom before one is typed) sends nothing anywhere
const languageModelIsOnline = (s: Settings) => s.llmBaseUrl.trim() !== '' && !isOnThisNetwork(s.llmBaseUrl);
const languageModelOnline = (s: Settings) => s.afterRecognition !== 'asSpoken' && languageModelIsOnline(s);

/** With these settings, audio or text goes to a service on the internet. */
export const isOnline = (s: Settings) => recognitionOnline(s) || languageModelOnline(s);

/** A rewrite would go to one. It has a key from the start, so this alone is no reason to ask. */
export const rewritesOnline = (s: Settings) => s.rewriteHotkey !== null && languageModelIsOnline(s);

/** Saving `patch` would start sending something online that was not sent before. */
export function startsOnline(before: Settings, patch: Partial<Settings>): boolean {
  const after = { ...before, ...patch };
  // as the Rust side saves it: another service brings its own address
  if (patch.llmProvider !== undefined && patch.llmProvider !== before.llmProvider && patch.llmBaseUrl === undefined) {
    after.llmBaseUrl = llmService(patch.llmProvider)?.baseUrl ?? '';
  }
  return (recognitionOnline(after) && !recognitionOnline(before)) || (languageModelOnline(after) && !languageModelOnline(before));
}
