<script lang="ts">
  import type { SortStore } from "../lib/sort.svelte";
  import Icon from "./Icon.svelte";

  let { sort }: { sort: SortStore } = $props();

  const title = $derived(`Sort by ${sort.other}`);
</script>

<button class="round-btn" {title} aria-label={title} onclick={() => sort.toggle()}>
  <Icon name="sort" />
</button>

<style>
  /* Right end of the page header. */
  button {
    align-self: center;
    margin-left: auto;
  }
</style>
