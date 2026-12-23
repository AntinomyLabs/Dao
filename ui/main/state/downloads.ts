// Progress of on-device model downloads, by model id. Kept outside the Recognition page so a
// download that started there still shows after leaving and coming back.

import { on, type LocalModel, type ModelDownload } from '../../shared/api';
import { savedLang } from '../../shared/lang';
import { messageStrings, reason } from '../../shared/messages';
import { strings } from '../i18n';
import { notify } from './notices';
import { createStore } from './store';

export const downloads = createStore<Record<string, ModelDownload>>({});

export function listenForDownloads() {
  on('model-download', (progress) => {
    // on its way still when the download was cancelled
    if (downloads.get()[progress.id]?.done && !progress.done) return;
    downloads.update((all) => ({ ...all, [progress.id]: progress }));
    if (progress.error && progress.error.cause !== 'none') notify('error', strings().recognition.downloadFailed(reason(progress.error, messageStrings(savedLang()))));
  });
}

/** Takes in downloads begun before this window was opened; how far they are comes with the next event. */
export function takeOver(models: LocalModel[]) {
  for (const { id, downloading } of models) if (downloading && !downloads.get()[id]) markStarted(id);
}

/** Marks a download as started before its first event arrives. */
export function markStarted(id: string) {
  downloads.update((all) => ({ ...all, [id]: { id, received: 0, total: 0, done: false, error: null } }));
}

/** Drops one that is over, e.g. once its model is deleted again, or that could not start. */
export function forget(id: string) {
  downloads.update((all) => {
    const rest = { ...all };
    delete rest[id];
    return rest;
  });
}
