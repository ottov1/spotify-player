<script lang="ts">
  import AlbumGrid from "../components/AlbumGrid.svelte";
  import { library } from "../lib/library.svelte";
</script>

<header>
  <h1>Albums</h1>
  <span class="muted">{library.albums.length} saved</span>
</header>

{#if library.loading && library.albums.length === 0}
  <p class="muted">Loading your library…</p>
{:else if library.albums.length === 0}
  <p class="muted">No saved albums yet. Find some in Search.</p>
{:else}
  <AlbumGrid albums={library.albums} marks="hide" />
{/if}

<style>
  header {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin-bottom: 24px;
  }

  h1 {
    font-size: 30px;
  }
</style>
