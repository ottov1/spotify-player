<script lang="ts">
  import ArtistGrid from "../components/ArtistGrid.svelte";
  import { library } from "../lib/library.svelte";
</script>

<header>
  <h1>Artists</h1>
  <span class="muted">{library.artists.length} followed</span>
</header>

{#if library.loading && library.artists.length === 0}
  <p class="muted">Loading your library…</p>
{:else if library.artists.length === 0}
  <p class="muted">You don't follow any artists yet.</p>
{:else}
  <ArtistGrid artists={library.artists} />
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
