// Models from a service's list, written for people: names, prices, and search.

import type { CatalogModel } from '../../shared/api';

/** "Qwen3.8 Flash" for OpenRouter's "Qwen: Qwen3.8 Flash": the id beside it names the maker. */
export const shortName = (name: string) => name.slice(name.indexOf(': ') + 1).trim();

/** Every word of the query is in the id or the name, in any order, any case. */
export function matcher(query: string): (model: CatalogModel) => boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return (model) => {
    const id = model.id.toLowerCase();
    const name = model.name.toLowerCase();
    return words.every((word) => id.includes(word) || name.includes(word));
  };
}

const cents = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', minimumFractionDigits: 2, maximumFractionDigits: 3 });
const fractions = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD', maximumSignificantDigits: 3 });
/** "$0.10", "$17.60", and below a cent "$0.0045" (speech is priced per minute). */
const usd = { format: (dollars: number) => (dollars >= 0.01 ? cents : fractions).format(dollars) };

/** "$0.15 / $0.47" per million tokens, or "$0.0045" per minute; null when the list has no price. */
export function price(model: CatalogModel): string | null {
  if (model.pricePerMinute !== null) return usd.format(model.pricePerMinute);
  if (model.priceIn === null || model.priceOut === null) return null;
  return `${usd.format(model.priceIn)} / ${usd.format(model.priceOut)}`;
}

export const isFree = (model: CatalogModel) =>
  model.pricePerMinute === 0 || (model.pricePerMinute === null && model.priceIn === 0 && model.priceOut === 0);
