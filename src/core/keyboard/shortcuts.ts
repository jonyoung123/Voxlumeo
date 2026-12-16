/**
 * Keyboard shortcut primitives.
 *
 * Shortcuts match on `KeyboardEvent.code` (physical key) so that Option/Alt
 * combinations on macOS — which change `event.key` to symbols — still work.
 * Shortcuts are always suppressed while the user is typing.
 */

export interface ShortcutChord {
  /** Physical key code, e.g. "Digit1", "KeyB", "ArrowRight", "Space". */
  code: string;
  alt?: boolean;
  shift?: boolean;
  /** Cmd on macOS, Ctrl elsewhere. */
  mod?: boolean;
}

export interface ShortcutDefinition {
  id: string;
  label: string;
  chord: ShortcutChord;
  /** Shortcuts that can change public output must say so (shown in Settings). */
  affectsAudience: boolean;
}

const EDITABLE_INPUT_TYPES = new Set([
  "text",
  "search",
  "email",
  "number",
  "password",
  "tel",
  "url",
  "date",
  "datetime-local",
  "month",
  "time",
  "week",
]);

/** True if the event target is somewhere the user can type. */
export function isEditableTarget(target: EventTarget | null): boolean {
  if (!target || typeof (target as Element).closest !== "function") return false;
  const element = target as HTMLElement;
  if (element.isContentEditable) return true;
  if (element.closest("[contenteditable=''], [contenteditable='true']")) return true;
  if (element instanceof HTMLTextAreaElement || element instanceof HTMLSelectElement) {
    return true;
  }
  if (element instanceof HTMLInputElement) {
    return EDITABLE_INPUT_TYPES.has(element.type);
  }
  return element.getAttribute("role") === "textbox";
}

export function isMacPlatform(): boolean {
  if (typeof navigator === "undefined") return false;
  return /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
}

export function matchesChord(event: KeyboardEvent, chord: ShortcutChord, mac = isMacPlatform()): boolean {
  if (event.code !== chord.code) return false;
  const modPressed = mac ? event.metaKey : event.ctrlKey;
  const otherModPressed = mac ? event.ctrlKey : event.metaKey;
  return (
    !!chord.alt === event.altKey &&
    !!chord.shift === event.shiftKey &&
    !!chord.mod === modPressed &&
    !otherModPressed
  );
}

const CODE_LABELS: Record<string, string> = {
  ArrowLeft: "←",
  ArrowRight: "→",
  ArrowUp: "↑",
  ArrowDown: "↓",
  Space: "Space",
  Escape: "Esc",
  Enter: "Enter",
  Period: ".",
  Comma: ",",
};

/** Human-readable key parts, e.g. ["⌥", "1"] on macOS or ["Alt", "1"] elsewhere. */
export function formatChord(chord: ShortcutChord, mac = isMacPlatform()): string[] {
  const parts: string[] = [];
  if (chord.mod) parts.push(mac ? "⌘" : "Ctrl");
  if (chord.alt) parts.push(mac ? "⌥" : "Alt");
  if (chord.shift) parts.push(mac ? "⇧" : "Shift");
  const key =
    CODE_LABELS[chord.code] ??
    chord.code.replace(/^Digit/, "").replace(/^Key/, "").replace(/^Numpad/, "Num ");
  parts.push(key);
  return parts;
}

/** Value for the `aria-keyshortcuts` attribute, e.g. "Alt+1". */
export function ariaKeys(chord: ShortcutChord, mac = isMacPlatform()): string {
  const parts: string[] = [];
  if (chord.mod) parts.push(mac ? "Meta" : "Control");
  if (chord.alt) parts.push("Alt");
  if (chord.shift) parts.push("Shift");
  parts.push(chord.code.replace(/^Digit/, "").replace(/^Key/, ""));
  return parts.join("+");
}
