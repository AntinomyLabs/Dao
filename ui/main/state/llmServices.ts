// The language model services, as the Rust side lists them: built in, so read once.

import { listLlmProviders, type LlmProvider, type LlmService } from '../../shared/api';

let services: LlmService[] = [];

export async function loadLlmServices() {
  services = await listLlmProviders();
}

/** In the order Settings lists them. */
export const llmServices = (): LlmService[] => services;
export const llmService = (id: LlmProvider): LlmService | undefined => services.find((s) => s.id === id);
