<script lang="ts">
  import AlbumGrid from "../components/AlbumGrid.svelte";
  import WikiBio from "../components/WikiBio.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import SaveButton from "../components/SaveButton.svelte";
  import { api, type Bio, type ArtistDetail } from "../lib/api";

  let { id }: { id: string } = $props();

  let detail = $state<ArtistDetail | null>(null);
  let error = $state<string | null>(null);
  let bio = $state<Bio | null>(null);

  $effect(() => {
    const artistId = id;
    detail = null;
    error = null;
    bio = null;
    api.artist(artistId).then((d) => (detail = d)).catch((e) => (error = String(e)));

    // Bio is optional extra: load alongside, drop if the user navigated on, ignore failures.
    api
      .artistBio(artistId)
      .then((b) => id === artistId && (bio = b))
      .catch((e) => console.warn("artist bio:", e));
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
        <button
          class="round-btn"
          title="Search the web"
          aria-label="Search the web"
          onclick={() => api.searchWeb(`${artist.name} music`)}
        >
          <Icon name="search" size={20} />
        </button>
      </div>
    </div>
  </header>

  {#if bio}
    <WikiBio {bio} />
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
