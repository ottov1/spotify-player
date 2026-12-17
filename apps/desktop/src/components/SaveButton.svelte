<script lang="ts">
  // Heart toggle for saving albums / following artists. Icon only; labels name it on hover.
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

<button
  class="round-btn"
  class:saved
  disabled={busy}
  title={saved ? labels.on : labels.off}
  aria-label={saved ? labels.on : labels.off}
  onclick={toggle}
>
  <Icon name="heart" size={20} filled={saved} />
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
