<script lang="ts">
  // Phone-style bottom navigation: the sidebar's sections plus Settings.
  import { router, type Route } from "../lib/router.svelte";
  import { SECTIONS } from "../lib/sections";
  import Icon, { type IconName } from "./Icon.svelte";

  const TABS: { route: Route; label: string; icon: IconName }[] = [
    ...SECTIONS,
    { route: { name: "settings" }, label: "Settings", icon: "gear" },
  ];

  // Album/artist pages keep their parent tab highlighted.
  const section = $derived(router.stack[0].name);
</script>

<nav>
  {#each TABS as tab (tab.label)}
    <button class:active={section === tab.route.name} onclick={() => router.root(tab.route)}>
      <Icon name={tab.icon} size={22} />
      <span>{tab.label}</span>
    </button>
  {/each}
</nav>

<style>
  nav {
    grid-column: 1 / -1;
    display: flex;
    justify-content: space-around;
    padding: 6px 4px 10px;
    background: var(--surface);
    border-top: 1px solid var(--border);
  }

  button {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    padding: 4px 0;
    color: var(--text-3);
    font-size: 11px;
    font-weight: 600;
  }

  button.active {
    color: var(--text);
  }
</style>
