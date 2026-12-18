<script module lang="ts">
  // Survives navigating into a result and back.
  let lastQuery = $state("");
</script>

<script lang="ts">
  import AlbumGrid from "../components/AlbumGrid.svelte";
  import ArtistGrid from "../components/ArtistGrid.svelte";
  import Cover from "../components/Cover.svelte";
  import Icon from "../components/Icon.svelte";
  import TrackList from "../components/TrackList.svelte";
  import { api, type SearchResults } from "../lib/api";
  import { router } from "../lib/router.svelte";
  import { searchFocus } from "../lib/search.svelte";

  /** Wait for a typing pause before hitting the API. */
  const DEBOUNCE_MS = 300;

  let results = $state<SearchResults | null>(null);
  let error = $state<string | null>(null);
  let loadingMore = $state(false);

  let input = $state<HTMLInputElement>();

  // ⌘L: focus and select the query, ready to type over.
  $effect(() => {
    if (!searchFocus.requests || !input) return;
    input.focus();
    input.select();
  });

  // Drops responses for queries the user has already typed past.
  let requestId = 0;

  $effect(() => {
    const q = lastQuery.trim();
    const id = ++requestId;
    error = null;

    if (!q) {
      results = null;
      return;
    }

    const timer = setTimeout(async () => {
      try {
        const r = await api.search(q, 0);
        if (id === requestId) results = r;
      } catch (e) {
        if (id === requestId) error = String(e);
      }
    }, DEBOUNCE_MS);

    return () => clearTimeout(timer);
  });

  async function more() {
    if (!results?.next_offset) return;

    loadingMore = true;
    try {
      const page = await api.search(lastQuery.trim(), results.next_offset);
      results = {
        library: results.library,
        artists: [...results.artists, ...page.artists],
        albums: [...results.albums, ...page.albums],
        tracks: [...results.tracks, ...page.tracks],
        // Keep the first page's order: sections don't jump while paging.
        sections: results.sections,
        next_offset: page.next_offset,
      };
    } catch (e) {
      error = String(e);
    } finally {
      loadingMore = false;
    }
  }

  const empty = $derived(
    results !== null &&
      !results.library.length &&
      !results.artists.length &&
      !results.albums.length &&
      !results.tracks.length,
  );
</script>

<div class="box">
  <Icon name="search" size={18} />
  <!-- svelte-ignore a11y_autofocus -->
  <input
    type="search"
    placeholder="Artists, albums, songs — try artist:radiohead year:1997"
    bind:value={lastQuery}
    bind:this={input}
    autofocus
    spellcheck="false"
  />
</div>

{#if error}
  <p class="error">{error}</p>
{/if}

{#if empty}
  <p class="muted">No results for “{lastQuery}”.</p>
{/if}

{#if results}
  {#if results.library.length}
    <h2 class="section-title">In your library</h2>
    <div class="hits">
      {#each results.library as hit (hit.uri)}
        <button class="hit" onclick={() => router.push({ name: hit.kind, id: hit.id })}>
          <div class="hit-art"><Cover src={hit.image} alt={hit.name} round={hit.kind === "artist"} /></div>
          <div class="hit-text">
            <div class="hit-name">{hit.name}</div>
            <div class="muted hit-sub">{hit.kind === "album" ? hit.subtitle : "Artist"}</div>
          </div>
        </button>
      {/each}
    </div>
  {/if}

  {#each results.sections as section (section)}
    {#if section === "tracks" && results.tracks.length}
      <h2 class="section-title">Songs</h2>
      <TrackList tracks={results.tracks} variant="search" />
    {:else if section === "artists" && results.artists.length}
      <h2 class="section-title">Artists</h2>
      <ArtistGrid artists={results.artists} />
    {:else if section === "albums" && results.albums.length}
      <h2 class="section-title">Albums</h2>
      <AlbumGrid albums={results.albums} />
    {/if}
  {/each}

  {#if results.next_offset}
    <div class="more">
      <button class="pill" disabled={loadingMore} onclick={more}>
        {loadingMore ? "Loading…" : "Show more"}
      </button>
    </div>
  {/if}
{/if}

<style>
  .box {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 46px;
    padding: 0 16px;
    border-radius: 23px;
    background: var(--surface);
    border: 1px solid var(--border);
    color: var(--text-3);
    max-width: 560px;
  }

  .box:focus-within {
    border-color: var(--accent);
  }

  input {
    flex: 1;
    border: none;
    outline: none;
    background: none;
    font-size: 15px;
    color: var(--text);
    user-select: text;
  }

  .hits {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
    gap: 10px;
  }

  .hit {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px;
    border-radius: 8px;
    background: var(--surface);
    border: 1px solid var(--border);
    text-align: left;
    min-width: 0;
  }

  .hit:hover {
    background: var(--surface-2);
  }

  .hit-art {
    width: 48px;
    flex: none;
  }

  .hit-text {
    min-width: 0;
  }

  .hit-name,
  .hit-sub {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .hit-name {
    font-weight: 600;
  }

  .hit-sub {
    font-size: 13px;
  }

  .more {
    display: flex;
    justify-content: center;
    margin: 28px 0 8px;
  }
</style>
