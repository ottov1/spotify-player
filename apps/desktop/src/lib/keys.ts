// Shared keyboard-shortcut helpers.

// Text fields where keys must type, not trigger shortcuts.
const TYPING_SELECTOR = "input:not([type=range]), textarea, select, [contenteditable]";

/** True when the key event comes from a text field. */
export function isTyping(e: KeyboardEvent): boolean {
  return e.target instanceof Element && e.target.closest(TYPING_SELECTOR) !== null;
}
