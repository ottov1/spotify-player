<script lang="ts">
  // Small heart shown when an artist is followed or an album is saved.
  import { library } from "../lib/library.svelte";
  import Icon from "./Icon.svelte";

  let { kind, id }: { kind: "artist" | "album"; id: string } = $props();

  const liked = $derived(kind === "artist" ? library.isFollowed(id) : library.isSaved(id));
</script>

{#if liked}
  <span class="mark" title={kind === "artist" ? "Following" : "Saved"}><Icon name="heart" size={12} /></span>
{/if}

<style>
  .mark {
    display: inline-flex;
    flex: none;
    margin-left: 4px;
    vertical-align: middle;
    color: var(--accent);
  }
</style>
