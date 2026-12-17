// Top-level sections (sidebar and tab bar) and their keyboard shortcuts.

import type { IconName } from "../components/Icon.svelte";
import { isTyping } from "./keys";
import { router, type Route } from "./router.svelte";
import { searchFocus } from "./search.svelte";

export const SECTIONS: { route: Route; label: string; icon: IconName }[] = [
  { route: { name: "queue" }, label: "Queue", icon: "queue" },
  { route: { name: "albums" }, label: "Albums", icon: "album" },
  { route: { name: "artists" }, label: "Artists", icon: "artist" },
  { route: { name: "search" }, label: "Search", icon: "search" },
];

/** ⌘1 → first section, ⌘2 → second, … Bare digits too, except while typing. ⌘L → search. */
export function onSectionKey(e: KeyboardEvent) {
  if (e.altKey || e.ctrlKey || e.shiftKey) return;
  if (!e.metaKey && isTyping(e)) return;

  // ⌘L: jump to search, like the Spotify app.
  if (e.metaKey && e.key.toLowerCase() === "l") {
    e.preventDefault();
    router.root({ name: "search" });
    searchFocus.request();
    return;
  }

  const index = Number(e.key) - 1;
  const target = SECTIONS[index];
  if (!target) return;

  e.preventDefault();
  router.root(target.route);
}
