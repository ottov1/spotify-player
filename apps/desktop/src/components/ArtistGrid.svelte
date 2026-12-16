<script lang="ts">
  import type { Artist } from "../lib/api";
  import { router } from "../lib/router.svelte";
  import Cover from "./Cover.svelte";

  let { artists }: { artists: Artist[] } = $props();
</script>

<div class="grid">
  {#each artists as artist (artist.uri)}
    <button class="tile" onclick={() => router.push({ name: "artist", id: artist.id })}>
      <Cover src={artist.image} alt={artist.name} round />
      <div class="name" title={artist.name}>{artist.name}</div>
      <div class="sub muted">Artist</div>
    </button>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 22px 18px;
  }

  .tile {
    min-width: 0;
    padding: 8px;
    margin: -8px;
    border-radius: 10px;
    text-align: center;
  }

  .tile:hover {
    background: var(--hover);
  }

  .name {
    margin-top: 10px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sub {
    font-size: 13px;
  }
</style>
