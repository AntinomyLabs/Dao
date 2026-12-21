// Everything the window needs before its first paint.

import { loadAppInfo } from './app';
import { loadDictation } from './dictation';
import { listenForDownloads } from './downloads';
import { loadLlmServices } from './llmServices';
import { listenForNotices } from './notices';
import { listenForPermissions } from './permissions';
import { loadSettings } from './settings';
import { loadSuggestions } from './suggestions';

export async function boot() {
  listenForNotices();
  listenForDownloads();
  await Promise.all([loadAppInfo(), loadSettings(), loadDictation(), listenForPermissions(), loadLlmServices(), loadSuggestions()]);
}
