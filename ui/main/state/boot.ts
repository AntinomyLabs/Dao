// Everything the window needs before its first paint.

import { strings } from '../i18n';
import { appInfo, loadAppInfo } from './app';
import { loadDictation } from './dictation';
import { listenForDownloads } from './downloads';
import { loadLlmServices } from './llmServices';
import { listenForNotices, notify } from './notices';
import { listenForPermissions } from './permissions';
import { loadSettings } from './settings';
import { listenForPages } from './navigation';
import { guessSpokenLanguage } from './spokenLanguage';
import { loadSuggestions } from './suggestions';

export async function boot() {
  listenForNotices();
  listenForDownloads();
  void listenForPages();
  await Promise.all([loadAppInfo(), loadSettings(), loadDictation(), listenForPermissions(), loadLlmServices(), loadSuggestions()]);
  await guessSpokenLanguage();
  if (appInfo().damaged.length > 0) notify('error', strings().notices.damaged(appInfo().damaged.join(', ')));
}
