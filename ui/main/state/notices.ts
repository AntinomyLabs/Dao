// Short messages in the corner: from the Rust side ('notice' events) and from failed calls.

import { on, type Notice } from '../../shared/api';
import { strings } from '../i18n';
import { createStore } from './store';

export interface Toast extends Notice {
  id: number;
}

const SECONDS = { info: 4, error: 8 };

export const notices = createStore<Toast[]>([]);
let nextId = 1;

export function notify(kind: Notice['kind'], text: string) {
  const id = nextId++;
  notices.update((list) => [...list.slice(-2), { id, kind, text }]);
  setTimeout(() => dismiss(id), SECONDS[kind] * 1000);
}

export function notifyError(error: unknown) {
  notify('error', error instanceof Error ? error.message : String(error));
}

export function dismiss(id: number) {
  notices.update((list) => list.filter((toast) => toast.id !== id));
}

export function listenForNotices() {
  on('notice', ({ kind, about, text }) => notify(kind, about ? strings().notices[about] : text));
}
