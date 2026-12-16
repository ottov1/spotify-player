<script lang="ts">
  import AlbumGrid from "../components/AlbumGrid.svelte";
  import Cover from "../components/Cover.svelte";
  import SaveButton from "../components/SaveButton.svelte";
  import { api, type ArtistDetail } from "../lib/api";

  let { id }: { id: string } = $props();

  let detail = $state<ArtistDetail | null>(null);
  let error = $state<string | null>(null);

  $effect(() => {
    const artistId = id;
    detail = null;
    error = null;
    api.artist(artistId).then((d) => (detail = d)).catch((e) => (error = String(e)));
  });

  const albums = $derived(detail?.albums.filter((a) => a.album_type !== "single") ?? []);
  const singles = $derived(detail?.albums.filter((a) => a.album_type === "single") ?? []);
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !detail}
  <p class="muted">Loading…</p>
{:else}
  {@const artist = detail.artist}
  <header>
    <div class="art"><Cover src={artist.image} alt={artist.name} round /></div>
    <div class="info">
      <div class="kind muted">Artist</div>
      <h1>{artist.name}</h1>
      {#if artist.genres.length}
        <div class="muted">{artist.genres.join(" · ")}</div>
      {/if}
      <div class="actions">
        <SaveButton uri={artist.uri} bind:saved={detail.followed} labels={{ on: "Following", off: "Follow" }} />
      </div>
    </div>
  </header>

  {#if albums.length}
    <h2 class="section-title">Albums</h2>
    <AlbumGrid {albums} subtitle="year" />
  {/if}

  {#if singles.length}
    <h2 class="section-title">Singles & EPs</h2>
    <AlbumGrid albums={singles} subtitle="year" />
  {/if}
{/if}

<style>
  header {
    display: flex;
    align-items: flex-end;
    gap: 28px;
    margin-bottom: 8px;
  }

  .art {
    width: 200px;
    flex: none;
  }

  .kind {
    font-size: 13px;
    font-weight: 600;
  }

  h1 {
    font-size: 44px;
    line-height: 1.1;
    margin: 6px 0 8px;
  }

  .actions {
    margin-top: 18px;
  }
</style>
