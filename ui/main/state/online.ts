// Where audio and text go. Until the note on online services is accepted the Rust side sends
// nothing online; these say when the window should show that note first.

import type { Settings } from '../../shared/api';
import { llmService } from './llmServices';

/** This computer or the local network, as is_on_this_network in crates/cloud/src/address.rs decides. */
export function isOnThisNetwork(address: string): boolean {
  let url: URL;
  try {
    url = new URL(address.trim());
  } catch {
    return false;
  }
  // "localhost:11434" without http:// reads as an address of the kind "localhost:"
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return false;
  const host = url.hostname.replace(/^\[|\]$/g, '');
  // URL writes every IPv4 address as four numbers
  if (/^[\d.]+$/.test(host)) {
    const [a, b] = host.split('.').map(Number);
    const isPrivate = a === 10 || (a === 192 && b === 168) || (a === 172 && b >= 16 && b <= 31);
    const isTailscale = a === 100 && b >= 64 && b <= 127;
    return host === '0.0.0.0' || a === 127 || (a === 169 && b === 254) || isPrivate || isTailscale;
  }
  // IPv6: this computer, unique local (fc00::/7) and link-local (fe80::/10) addresses
  if (host.includes(':')) return host === '::1' || host === '::' || /^(f[cd][\da-f]{2}|fe[89ab][\da-f]):/i.test(host);
  // no site on the internet has a name without a dot
  return !host.includes('.') || host.endsWith('.local');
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
