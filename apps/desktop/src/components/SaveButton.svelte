<script lang="ts">
  // Heart toggle for saving albums / following artists.
  import { library } from "../lib/library.svelte";
  import Icon from "./Icon.svelte";

  let {
    uri,
    saved = $bindable(),
    labels,
  }: { uri: string; saved: boolean; labels: { on: string; off: string } } = $props();

  let busy = $state(false);

  async function toggle() {
    busy = true;
    try {
      saved = await library.setSaved(uri, !saved);
    } finally {
      busy = false;
    }
  }
</script>

<button class="pill" class:saved disabled={busy} onclick={toggle}>
  <Icon name="heart" size={16} filled={saved} />
  {saved ? labels.on : labels.off}
</button>

<style>
  .saved {
    color: var(--accent);
    border-color: var(--accent);
  }

  button:disabled {
    opacity: 0.6;
  }
</style>
