<script lang="ts">
  // One continuous list: history (oldest → newest) · now playing · upcoming queue.
  // Opens scrolled so only the last few history rows show above "Now playing".
  import { tick } from "svelte";
  import Cover from "../components/Cover.svelte";
  import LikedMark from "../components/LikedMark.svelte";
  import type { NowPlaying, QueueItem, QueueSource } from "../lib/api";
  import { clock } from "../lib/api";
  import { history } from "../lib/history.svelte";
  import { player } from "../lib/player.svelte";
  import { router } from "../lib/router.svelte";

  const SECTION_TITLES: Record<QueueSource, string> = {
    queue: "Next in queue",
    context: "Next from the album",
    autoplay: "Autoplay",
    upcoming: "Up next",
  };

  /** History rows left visible above "Now playing" on open. */
  const VISIBLE_HISTORY_ROWS = 2;

  const MS_PER_MINUTE = 60_000;
  const MINUTES_PER_HOUR = 60;
  const HOURS_PER_DAY = 24;

  type Section = { source: QueueSource; items: QueueItem[] };

  const current = $derived(player.state.track);

  // Oldest first, without a leading repeat of what's playing now.
  const played = $derived.by(() => {
    const newestFirst = [...history.items];
    while (newestFirst[0] && newestFirst[0].track.uri === current?.uri) newestFirst.shift();
    return newestFirst.reverse();
  });

  // Consecutive entries with the same source form one section, in play order.
  const sections = $derived.by(() => {
    const result: Section[] = [];
    for (const item of player.state.queue) {
      const last = result.at(-1);
      if (last?.source === item.source) {
        last.items.push(item);
        continue;
      }
      result.push({ source: item.source, items: [item] });
    }
    return result;
  });

  let list: HTMLElement | undefined = $state();

  // Hidden until positioned, so the list never flashes at the top first.
  let positioned = $state(false);

  // Runs on every Queue selection (each sidebar click makes a new route) and once history arrives.
  // tick() lets the app's scroll-to-top for the new route happen first.
  $effect(() => {
    void router.current;
    if (!history.loaded) return;

    tick().then(() => {
      scrollToNowPlaying();
      positioned = true;
    });
  });

  /** Puts the Nth-from-last history row at the top, e.g. the last 2 stay visible. */
  function scrollToNowPlaying() {
    const rows = list?.querySelectorAll<HTMLElement>("[data-played]");
    if (!rows?.length) return;

    const anchor = rows[Math.max(0, rows.length - VISIBLE_HISTORY_ROWS)];
    anchor.scrollIntoView({ block: "start" });
  }

  /** "2026-12-17T10:05:00Z" → "just now" | "5 min ago" | "3 h ago" | "2 d ago" */
  function ago(iso: string): string {
    const minutes = Math.floor((Date.now() - Date.parse(iso)) / MS_PER_MINUTE);
    if (minutes < 1) return "just now";
    if (minutes < MINUTES_PER_HOUR) return `${minutes} min ago`;

    const hours = Math.floor(minutes / MINUTES_PER_HOUR);
    if (hours < HOURS_PER_DAY) return `${hours} h ago`;
    return `${Math.floor(hours / HOURS_PER_DAY)} d ago`;
  }
</script>

{#snippet row(track: NowPlaying, kind: "played" | "playing" | "upcoming", meta: string)}
  <div class="row {kind}" data-played={kind === "played" ? "" : undefined}>
    <div class="thumb"><Cover src={track.image} alt={track.album?.name ?? ""} /></div>

    <div class="title">
      <div class="name">
        {#if track.album?.id}
          {@const albumId = track.album.id}
          <button class="link" onclick={() => router.push({ name: "album", id: albumId })}>{track.name}</button>
        {:else}
          {track.name}
        {/if}
      </div>
      <div class="artists muted">
        {#each track.artists as artist, i (i)}
          {#if i > 0},&nbsp;{/if}
          {#if artist.id}
            {@const artistId = artist.id}
            <button class="link" onclick={() => router.push({ name: "artist", id: artistId })}>{artist.name}</button>
            <LikedMark kind="artist" id={artistId} />
          {:else}
            {artist.name}
          {/if}
        {/each}
        {#if track.album}
          {@const album = track.album}
          &nbsp;·&nbsp;
          <span class="album">
            {#if album.id}
              {@const albumId = album.id}
              <button class="link" onclick={() => router.push({ name: "album", id: albumId })}>{album.name}</button>
              <LikedMark kind="album" id={albumId} />
            {:else}
              <span class="album-name">{album.name}</span>
            {/if}
          </span>
        {/if}
      </div>
    </div>

    <span class="meta muted">{meta}</span>
  </div>
{/snippet}

<div bind:this={list} class:hidden={!positioned}>
  <h1>Queue</h1>

  {#if history.error}
    <p class="error">History unavailable: {history.error}</p>
  {/if}

  {#if played.length > 0}
    <h2 class="section-title">Recently played</h2>
    {#each played as item (item.played_at + item.track.uri)}
      {@render row(item.track, "played", ago(item.played_at))}
    {/each}
  {/if}

  {#if current}
    <h2 class="section-title">Now playing</h2>
    {@render row(current, "playing", current.duration_ms ? clock(current.duration_ms) : "")}
  {/if}

  {#each sections as section, i (i)}
    <h2 class="section-title">{SECTION_TITLES[section.source]}</h2>
    {#each section.items as item (item.uid)}
      {@render row(item.track, "upcoming", item.track.duration_ms ? clock(item.track.duration_ms) : "")}
    {/each}
  {/each}

  {#if !current && sections.length === 0}
    <p class="muted">Nothing queued. Play an album to fill it.</p>
  {/if}

  <!-- Lets the list scroll far enough to pin "Now playing" near the top even when the queue is short. -->
  <div class="tail"></div>
</div>

<style>
  h1 {
    font-size: 30px;
    margin-bottom: 8px;
  }

  .row {
    display: grid;
    grid-template-columns: 40px 1fr auto;
    align-items: center;
    gap: 12px;
    height: 54px;
    padding: 0 12px;
    border-radius: 8px;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.played {
    opacity: 0.6;
    scroll-margin-top: 12px;
  }

  .row.played:hover {
    opacity: 1;
  }

  .row.playing .name {
    color: var(--accent);
  }

  .thumb {
    width: 40px;
  }

  .title {
    min-width: 0;
  }

  .name,
  .artists {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .name {
    font-weight: 500;
  }

  .artists {
    font-size: 13px;
  }

  /* Artists keep their width; the album shrinks and ends in "…" (buttons can't be cut mid-text otherwise). */
  .artists {
    display: flex;
    align-items: center;
  }

  .album {
    display: flex;
    align-items: center;
    flex: 0 1 auto;
    min-width: 0;
  }

  .album .link,
  .album-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    font-variant-numeric: tabular-nums;
    font-size: 13px;
  }

  .hidden {
    visibility: hidden;
  }

  .tail {
    height: 60vh;
  }
</style>
