import { isMac } from "../lib/platform";

const MODIFIER_KEYS = new Set([
  "Control",
  "Shift",
  "Alt",
  "Meta",
  "OS",
  "AltGraph",
]);

/** Keys that are fine as a global shortcut without a modifier. */
const STANDALONE = /^(F\d{1,2}|PrintScreen|Pause|ScrollLock)$/;

/**
 * Turns a key event into an accelerator understood by the global-shortcut plugin,
 * e.g. `Ctrl+Shift+KeyS`. Returns `null` for a lone modifier press.
 */
export function acceleratorFromEvent(e: KeyboardEvent): string | null {
  if (MODIFIER_KEYS.has(e.key)) return null;
  const parts = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Super");
  parts.push(e.code);
  return parts.join("+");
}

export function needsModifier(accelerator: string) {
  return !accelerator.includes("+") && !STANDALONE.test(accelerator);
}

/** A Mac's modifier symbols, in the order macOS always lists them. */
const MAC_MODIFIERS: [string, string][] = [
  ["Ctrl", "⌃"],
  ["Alt", "⌥"],
  ["Shift", "⇧"],
  ["Super", "⌘"],
];

const MAC_ARROWS: Record<string, string> = {
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
};

/** `Ctrl+Shift+KeyS` → `["Ctrl", "Shift", "S"]` for display, or `["⌃", "⇧", "S"]` on a Mac. */
export function acceleratorParts(accelerator: string) {
  let parts = accelerator.split("+");
  if (isMac) {
    const symbols = MAC_MODIFIERS.filter(([name]) => parts.includes(name));
    const keys = parts.filter((p) => !MAC_MODIFIERS.some(([m]) => m === p));
    parts = [
      ...symbols.map(([, symbol]) => symbol),
      ...keys.map((key) => MAC_ARROWS[key] ?? key),
    ];
  }
  return parts.map((part) =>
    part
      .replace(/^Key([A-Z])$/, "$1")
      .replace(/^Digit(\d)$/, "$1")
      .replace(/^Numpad(\w+)$/, "Num $1")
      .replace(/^Arrow(\w+)$/, "$1")
      .replace("PrintScreen", "PrtSc")
      .replace("Super", "Win"),
  );
}

/** The accelerator in one piece: `Ctrl+Shift+S`, or `⌃⇧S` on a Mac. */
export const acceleratorText = (accelerator: string) =>
  acceleratorParts(accelerator).join(isMac ? "" : "+");
