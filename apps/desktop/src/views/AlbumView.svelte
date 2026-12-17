<script lang="ts">
  import Cover from "../components/Cover.svelte";
  import LikedMark from "../components/LikedMark.svelte";
  import Icon from "../components/Icon.svelte";
  import SaveButton from "../components/SaveButton.svelte";
  import TrackList from "../components/TrackList.svelte";
  import { api, clock, type AlbumDetail } from "../lib/api";
  import { router } from "../lib/router.svelte";

  let { id }: { id: string } = $props();

  let detail = $state<AlbumDetail | null>(null);
  let error = $state<string | null>(null);

  // Reload when navigating between albums.
  $effect(() => {
    const albumId = id;
    detail = null;
    error = null;
    api.album(albumId).then((d) => (detail = d)).catch((e) => (error = String(e)));
  });

  const totalMs = $derived(detail?.tracks.reduce((sum, t) => sum + t.duration_ms, 0) ?? 0);
</script>

{#if error}
  <p class="error">{error}</p>
{:else if !detail}
  <p class="muted">Loading…</p>
{:else}
  {@const album = detail.album}
  <header>
    <div class="art"><Cover src={album.image} alt={album.name} /></div>
    <div class="info">
      <div class="kind muted">{album.album_type || "album"}</div>
      <h1>{album.name}</h1>
      <div class="byline">
        {#each album.artists as artist, i (artist.uri)}
          {#if i > 0}<span class="muted">,&nbsp;</span>{/if}
          <button class="link strong" onclick={() => router.push({ name: "artist", id: artist.id })}>
            {artist.name}
          </button>
          <LikedMark kind="artist" id={artist.id} />
        {/each}
        <span class="muted">· {album.year} · {detail.tracks.length} songs · {clock(totalMs)}</span>
      </div>
      <div class="actions">
        <button class="pill primary" onclick={() => api.playAlbum(album.uri)}>
          <Icon name="play" size={16} /> Play
        </button>
        <SaveButton uri={album.uri} bind:saved={detail.saved} labels={{ on: "Saved", off: "Save" }} />
      </div>
    </div>
  </header>

  <TrackList tracks={detail.tracks} />
{/if}

<style>
  header {
    display: flex;
    align-items: flex-end;
    gap: 28px;
    margin-bottom: 28px;
  }

  .art {
    width: 220px;
    flex: none;
  }

  .info {
    min-width: 0;
  }

  .kind {
    text-transform: capitalize;
    font-size: 13px;
    font-weight: 600;
  }

  h1 {
    font-size: 40px;
    line-height: 1.1;
    margin: 6px 0 12px;
  }

  .byline {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px;
  }

  .strong {
    font-weight: 600;
  }

  .actions {
    display: flex;
    gap: 10px;
    margin-top: 18px;
  }
</style>
