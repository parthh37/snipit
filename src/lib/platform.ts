/** Wording and keys that differ between Windows and macOS. */

export const isMac = /Mac/i.test(navigator.userAgent);

/** The main modifier, as printed on the key: Ctrl on Windows, ⌘ on a Mac. */
export const MOD_KEY = isMac ? "⌘" : "Ctrl";

/** Where deleted files go. */
export const TRASH_NAME = isMac ? "Trash" : "Recycle Bin";

/** Where Snipit's icon sits while it runs. */
export const TRAY_NAME = isMac ? "menu bar" : "tray";

/** The default snips folder, for display. */
export const DEFAULT_FOLDER = isMac ? "Pictures/Snipit" : "Pictures\\Snipit";

/** Whether the main modifier is held: ⌘ on a Mac, Ctrl elsewhere. */
export const modHeld = (e: { ctrlKey: boolean; metaKey: boolean }) =>
  isMac ? e.metaKey : e.ctrlKey;

/**
 * Writes a Windows-style key combination the way this platform prints it:
 * `Ctrl+Shift+Z` stays as it is, or becomes `⇧⌘Z` on a Mac.
 */
export function keys(combo: string) {
  if (!isMac) return combo;
  const parts = combo.split("+");
  const key = parts.pop() ?? "";
  const has = (name: string) => parts.includes(name);
  return (
    (has("Alt") ? "⌥" : "") +
    (has("Shift") ? "⇧" : "") +
    (has("Ctrl") ? "⌘" : "") +
    key
  );
}
