// How a hotkey is written on each system: symbols in Apple's order on macOS ("Right ⌘",
// "⇧⌘Space"), names joined by + elsewhere ("Right Alt", "Shift+Win+Space"). A hotkey is a
// modifier tapped on its own ('rightCmd', 'fn') or a combination as the Rust side writes it
// ('Shift+Cmd+Space', 'F5'); see Hotkey in api.ts.

import type { AppInfo, Hotkey } from '../../shared/api';
import type { Strings } from '../strings';

type Platform = AppInfo['platform'];
type Modifier = 'Ctrl' | 'Opt' | 'Shift' | 'Cmd' | 'Fn';

export const DEFAULT_HOTKEY: Hotkey = 'rightAlt';
/** As `Hotkey::REWRITE` on the Rust side. */
export const defaultRewriteHotkey = (platform: Platform): Hotkey => (platform === 'macos' ? 'rightCmd' : 'rightCtrl');

const SYMBOLS: Record<Modifier, string> = { Ctrl: '⌃', Opt: '⌥', Shift: '⇧', Cmd: '⌘', Fn: 'fn' };
const MAC_NAMES: Record<Exclude<Modifier, 'Fn'>, string> = { Ctrl: 'Control', Opt: 'Option', Shift: 'Shift', Cmd: 'Command' };
const PC_NAMES: Record<Modifier, string> = { Ctrl: 'Ctrl', Opt: 'Alt', Shift: 'Shift', Cmd: 'Win', Fn: 'Fn' };
// fn first, then ⌃⌥⇧⌘, as in Apple's menus
const MAC_ORDER: string[] = ['Fn', 'Ctrl', 'Opt', 'Shift', 'Cmd'];

const MAC_KEYS: Record<string, string> = {
  Return: '↩', Enter: '↩', KeypadEnter: '⌤', Tab: '⇥', Delete: '⌫', ForwardDelete: '⌦', Escape: '⎋',
  Left: '←', Right: '→', Up: '↑', Down: '↓', PageUp: '⇞', PageDown: '⇟', Home: '↖', End: '↘', CapsLock: '⇪',
};
// handy-keys calls Backspace "Delete", as a Mac keyboard does
const PC_KEYS: Record<string, string> = {
  Return: 'Enter', Delete: 'Backspace', ForwardDelete: 'Delete', Escape: 'Esc',
  Left: '←', Right: '→', Up: '↑', Down: '↓', PageUp: 'PgUp', PageDown: 'PgDn',
};

const TAP = /^(left|right)(Alt|Cmd|Ctrl|Shift)$/;

/** A modifier tapped on its own, rather than a combination that is pressed. */
export const isTap = (hotkey: Hotkey) => hotkey === 'fn' || TAP.test(hotkey);

/** The modifier's symbol or name; anything unknown as it is written. */
function modifierName(modifier: string, platform: Platform) {
  if (!(modifier in SYMBOLS)) return modifier;
  const m = modifier as Modifier;
  if (platform === 'macos') return SYMBOLS[m];
  return m === 'Cmd' && platform === 'linux' ? 'Super' : PC_NAMES[m];
}

/** ⌘, ⌃, ⌥ on macOS and Ctrl, Alt, Win elsewhere: one of them keeps a combination out of typing. */
export function commandKeys(platform: Platform): string[] {
  const order = platform === 'macos' ? ['Cmd', 'Ctrl', 'Opt'] : ['Ctrl', 'Opt', 'Cmd'];
  return order.map((m) => modifierName(m, platform));
}

/** "Right ⌘", or with `long` "Right ⌘ Command", for where the symbol alone may not be known. */
function tapName(hotkey: Hotkey, platform: Platform, t: Strings, long: boolean) {
  if (hotkey === 'fn') return modifierName('Fn', platform);
  const [, side, key] = TAP.exec(hotkey)!;
  const modifier = key === 'Alt' ? 'Opt' : (key as 'Cmd' | 'Ctrl' | 'Shift');
  const name = `${side === 'left' ? t.keys.left : t.keys.right} ${modifierName(modifier, platform)}`;
  return long && platform === 'macos' ? `${name} ${MAC_NAMES[modifier]}` : name;
}

/** The keys of a combination, modifiers first, each as written on its key cap. */
function comboKeys(hotkey: Hotkey, platform: Platform, t: Strings) {
  const parts = hotkey.split('+');
  const key = parts.pop()!;
  const mac = platform === 'macos';
  // the Rust side writes either side of a modifier, but should one name a side it reads the same
  const modifiers = parts.map((part) => part.replace(/(Left|Right)$/, ''));
  if (mac) modifiers.sort((a, b) => MAC_ORDER.indexOf(a) - MAC_ORDER.indexOf(b));
  const keyName = key === 'Space' ? t.keys.space : ((mac ? MAC_KEYS : PC_KEYS)[key] ?? key);
  return [...modifiers.map((m) => modifierName(m, platform)), keyName];
}

/** For sentences and the sidebar: "Right ⌘", "⇧⌘Space", "Ctrl+Alt+D". */
export function hotkeyName(hotkey: Hotkey, platform: Platform, t: Strings) {
  if (isTap(hotkey)) return tapName(hotkey, platform, t, false);
  const keys = comboKeys(hotkey, platform, t);
  // symbols run together on a Mac, but "fnSpace" would not read
  return platform === 'macos' ? keys.join('').replace(/^fn/, 'fn ') : keys.join('+');
}

/** One key cap per key, for the settings: ["Right ⌘ Command"], or ["⇧", "⌘", "Space"]. */
export function hotkeyCaps(hotkey: Hotkey, platform: Platform, t: Strings) {
  return isTap(hotkey) ? [tapName(hotkey, platform, t, true)] : comboKeys(hotkey, platform, t);
}
