<script lang="ts">
  import { api, clock, type Track } from "../lib/api";
  import { player } from "../lib/player.svelte";
  import { router } from "../lib/router.svelte";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  // "album" view shows track numbers; "search" shows cover + album link instead.
  let { tracks, variant = "album" }: { tracks: Track[]; variant?: "album" | "search" } = $props();

  const nowUri = $derived(player.state.track?.uri);
  const isPlaying = $derived(player.state.status === "playing");
</script>

<div class="list">
  {#each tracks as track, i (track.uri + i)}
    {@const current = track.uri === nowUri}
    <div class="row" class:current class:with-album={variant === "search"} role="button" tabindex="0"
      ondblclick={() => api.playTrack(track)}
      onkeydown={(e) => e.key === "Enter" && api.playTrack(track)}
    >
      <button class="lead" title="Play" onclick={() => api.playTrack(track)}>
        {#if variant === "search"}
          <div class="thumb"><Cover src={track.album.image} alt="" /></div>
        {:else}
          <span class="num">{current && isPlaying ? "♪" : track.number}</span>
        {/if}
        <span class="hover-play"><Icon name="play" size={16} /></span>
      </button>

      <div class="title">
        <div class="name">{track.name}</div>
        <div class="artists muted">
          {#each track.artists as artist, j (artist.uri)}
            {#if j > 0},&nbsp;{/if}
            <button class="link" onclick={() => router.push({ name: "artist", id: artist.id })}>{artist.name}</button>
          {/each}
        </div>
      </div>

      {#if variant === "search"}
        <button class="album link muted" onclick={() => router.push({ name: "album", id: track.album.id })}>
          {track.album.name}
        </button>
      {/if}

      <span class="time muted">{clock(track.duration_ms)}</span>
    </div>
  {/each}
</div>

<style>
  .row {
    display: grid;
    grid-template-columns: 44px 1fr auto;
    align-items: center;
    gap: 12px;
    height: 54px;
    padding: 0 12px;
    border-radius: 8px;
  }

  .row.with-album {
    grid-template-columns: 44px 2fr 1fr auto;
  }

  /* Phone layout: no room for the album column. */
  :global(.compact) .row.with-album {
    grid-template-columns: 44px 1fr auto;
  }

  :global(.compact) .album {
    display: none;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.current .name,
  .row.current .num {
    color: var(--accent);
  }

  .lead {
    position: relative;
    width: 40px;
    height: 40px;
    display: grid;
    place-items: center;
  }

  .num {
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
  }

  .thumb {
    width: 40px;
  }

  .hover-play {
    position: absolute;
    inset: 0;
    display: none;
    place-items: center;
    border-radius: 4px;
  }

  .row:hover .hover-play {
    display: grid;
  }

  .row:hover .num {
    visibility: hidden;
  }

  .row:hover .thumb + .hover-play {
    background: rgba(0, 0, 0, 0.45);
    color: white;
  }

  .title {
    min-width: 0;
  }

  .name,
  .artists,
  .album {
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

  .album {
    text-align: left;
    font-size: 13px;
  }

  .time {
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
</style>
