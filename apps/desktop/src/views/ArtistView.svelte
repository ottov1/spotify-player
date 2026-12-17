<script lang="ts">
  import AlbumGrid from "../components/AlbumGrid.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import SaveButton from "../components/SaveButton.svelte";
  import { api, type ArtistBio, type ArtistDetail } from "../lib/api";

  let { id }: { id: string } = $props();

  let detail = $state<ArtistDetail | null>(null);
  let error = $state<string | null>(null);
  let bio = $state<ArtistBio | null>(null);
  let bioOpen = $state(false);

  /** Web search for the "Search web" button; the query is appended URL-encoded. */
  const WEB_SEARCH_URL = "https://www.google.com/search?q=";

  $effect(() => {
    const artistId = id;
    detail = null;
    error = null;
    bio = null;
    bioOpen = false;
    api.artist(artistId).then((d) => (detail = d)).catch((e) => (error = String(e)));

    // Bio is optional extra: load alongside, drop if the user navigated on, ignore failures.
    api
      .artistBio(artistId)
      .then((b) => id === artistId && (bio = b))
      .catch((e) => console.warn("artist bio:", e));
  });

  function searchWeb(name: string) {
    api.openUrl(WEB_SEARCH_URL + encodeURIComponent(`${name} music`));
  }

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
        <button class="pill" onclick={() => searchWeb(artist.name)}>
          <Icon name="search" size={16} /> Search web
        </button>
      </div>
    </div>
  </header>

  {#if bio}
    {@const source = bio.url}
    <section class="bio">
      <p class:clamped={!bioOpen}>{bio.summary}</p>
      <div class="bio-links muted">
        <button class="link" onclick={() => (bioOpen = !bioOpen)}>{bioOpen ? "Less" : "More"}</button>
        · <button class="link" onclick={() => api.openUrl(source)}>Wikipedia</button>
      </div>
    </section>
  {/if}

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
    display: flex;
    gap: 10px;
    margin-top: 18px;
  }

  .bio {
    max-width: 72ch;
    margin: 20px 0 8px;
  }

  .bio p {
    margin: 0 0 6px;
    line-height: 1.5;
    color: var(--text-2);
  }

  /* Collapsed: first 3 lines. */
  .clamped {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .bio-links {
    font-size: 13px;
  }
</style>
