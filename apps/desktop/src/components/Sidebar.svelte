<script lang="ts">
  import { isTyping } from "../lib/keys";
  import { library } from "../lib/library.svelte";
  import { router, type Route } from "../lib/router.svelte";
  import { searchFocus } from "../lib/search.svelte";
  import { theme } from "../lib/theme.svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  const SECTIONS: { route: Route; label: string; icon: IconName }[] = [
    { route: { name: "queue" }, label: "Queue", icon: "queue" },
    { route: { name: "albums" }, label: "Albums", icon: "album" },
    { route: { name: "artists" }, label: "Artists", icon: "artist" },
    { route: { name: "search" }, label: "Search", icon: "search" },
  ];

  // Album/artist pages keep their parent section highlighted.
  const section = $derived(router.stack[0].name);

  /** ⌘1 → first section, ⌘2 → second, … Bare digits too, except while typing. */
  function onKeydown(e: KeyboardEvent) {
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
</script>

<svelte:window onkeydown={onKeydown} />

<nav>
  <div class="brand">Player</div>

  {#each SECTIONS as s, i (s.label)}
    <button class="item" class:active={section === s.route.name} onclick={() => router.root(s.route)}>
      <Icon name={s.icon} />
      {s.label}
      <kbd>⌘{i + 1}</kbd>
    </button>
  {/each}

  <div class="spacer"></div>

  <button class="item small" disabled={library.syncing} onclick={() => library.sync()}>
    <span class:spin={library.syncing}><Icon name="sync" size={18} /></span>
    {library.syncing ? "Syncing…" : "Sync library"}
  </button>

  <button class="item small" class:active={section === "settings"} onclick={() => router.root({ name: "settings" })}>
    <Icon name="gear" size={18} />
    Settings
  </button>

  <button class="item small" onclick={() => theme.toggle()}>
    <Icon name={theme.current === "light" ? "moon" : "sun"} size={18} />
    {theme.current === "light" ? "Dark mode" : "Light mode"}
  </button>
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 18px 12px;
    background: var(--surface);
    border-right: 1px solid var(--border);
  }

  .brand {
    font-size: 20px;
    font-weight: 800;
    letter-spacing: -0.02em;
    padding: 4px 12px 18px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 40px;
    padding: 0 12px;
    border-radius: 8px;
    color: var(--text-2);
    font-weight: 600;
    text-align: left;
  }

  .item:hover {
    background: var(--hover);
    color: var(--text);
  }

  .item.active {
    background: var(--surface-2);
    color: var(--text);
  }

  .item.small {
    height: 34px;
    font-size: 13px;
    font-weight: 500;
  }

  kbd {
    margin-left: auto;
    font: inherit;
    font-size: 12px;
    color: var(--text-3);
    opacity: 0;
    transition: opacity 0.15s;
  }

  nav:hover kbd {
    opacity: 1;
  }

  .spacer {
    flex: 1;
  }

  .spin {
    display: grid;
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(-360deg);
    }
  }
</style>
