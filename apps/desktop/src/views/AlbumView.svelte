<script lang="ts">
  import WikiBio from "../components/WikiBio.svelte";
  import Cover from "../components/Cover.svelte";
  import LikedMark from "../components/LikedMark.svelte";
  import Icon from "../components/Icon.svelte";
  import SaveButton from "../components/SaveButton.svelte";
  import TrackList from "../components/TrackList.svelte";
  import { api, artistNames, clock, type Album, type AlbumDetail, type Bio } from "../lib/api";
  import { router } from "../lib/router.svelte";

  let { id }: { id: string } = $props();

  let detail = $state<AlbumDetail | null>(null);
  let error = $state<string | null>(null);
  let bio = $state<Bio | null>(null);

  // Reload when navigating between albums.
  $effect(() => {
    const albumId = id;
    detail = null;
    error = null;
    bio = null;
    api
      .album(albumId)
      .then((d) => {
        detail = d;
        loadBio(d.album);
      })
      .catch((e) => (error = String(e)));
  });

  // Optional extra: needs the album's name and artist, so it starts once the album is in.
  function loadBio(album: Album) {
    api
      .albumBio(album.id, album.name, album.artists[0]?.id ?? null)
      .then((b) => id === album.id && (bio = b))
      .catch((e) => console.warn("album bio:", e));
  }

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
        <button class="round-btn primary" title="Play" aria-label="Play" onclick={() => api.playAlbum(album.uri)}>
          <Icon name="play" size={24} />
        </button>
        <SaveButton uri={album.uri} bind:saved={detail.saved} labels={{ on: "Saved", off: "Save" }} />
        <button
          class="round-btn"
          title="Search the web"
          aria-label="Search the web"
          onclick={() => api.searchWeb(`${artistNames(album.artists)} ${album.name} album`)}
        >
          <Icon name="search" size={20} />
        </button>
      </div>
    </div>
  </header>

  {#if bio}
    <WikiBio {bio} />
  {/if}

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
    align-items: center;
    gap: 12px;
    margin-top: 18px;
  }

  /* Phone layout: cover above the title, smaller type. */
  :global(.compact) header {
    flex-direction: column;
    align-items: flex-start;
    gap: 16px;
  }

  :global(.compact) .art {
    width: 160px;
  }

  :global(.compact) h1 {
    font-size: 28px;
  }
</style>
