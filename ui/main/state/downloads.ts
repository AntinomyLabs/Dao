// Progress of on-device model downloads, by model id. Kept outside the Recognition page so a
// download that started there still shows after leaving and coming back.

import { on, type ModelDownload } from '../../shared/api';
import { savedLang } from '../../shared/lang';
import { messageStrings, reason } from '../../shared/messages';
import { strings } from '../i18n';
import { notify } from './notices';
import { createStore } from './store';

export const downloads = createStore<Record<string, ModelDownload>>({});

export function listenForDownloads() {
  on('model-download', (progress) => {
    downloads.update((all) => ({ ...all, [progress.id]: progress }));
    if (progress.error && progress.error.cause !== 'none') notify('error', strings().recognition.downloadFailed(reason(progress.error, messageStrings(savedLang()))));
  });
}

/** Marks a download as started before its first event arrives. */
export function markStarted(id: string) {
  downloads.update((all) => ({ ...all, [id]: { id, received: 0, total: 0, done: false, error: null } }));
}

/** Drops a finished download, e.g. once its model is deleted again. */
export function forget(id: string) {
  downloads.update((all) => {
    const rest = { ...all };
    delete rest[id];
    return rest;
  });
}
