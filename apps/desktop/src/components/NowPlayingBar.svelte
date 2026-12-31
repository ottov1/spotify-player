<script lang="ts">
  import { api, clock } from "../lib/api";
  import { isTyping } from "../lib/keys";
  import { player } from "../lib/player.svelte";
  import { router } from "../lib/router.svelte";
  import Cover from "./Cover.svelte";
  import LikedMark from "./LikedMark.svelte";
  import Icon from "./Icon.svelte";
  import VolumeControl from "./VolumeControl.svelte";

  const track = $derived(player.state.track);
  const playing = $derived(player.state.status === "playing");
  // Commands sent before the last session is restored get lost or restart the track.
  const ready = $derived(track !== null && !player.state.restoring);
  const duration = $derived(track?.duration_ms ?? 0);

  // While dragging, show the drag position instead of the live one.
  let scrubbing = $state<number | null>(null);
  const shownPosition = $derived(scrubbing ?? player.position);

  function commitSeek() {
    if (scrubbing === null) return;
    api.seek(Math.round(scrubbing));
    scrubbing = null;
  }

  // Space toggles playback anywhere, even with a button focused (which space would click).
  function onKeydown(e: KeyboardEvent) {
    if (e.code !== "Space" || e.metaKey || e.altKey || e.ctrlKey || e.shiftKey) return;
    if (isTyping(e)) return;

    e.preventDefault();
    if (e.repeat || !ready) return;
    api.toggle();
  }
</script>

<svelte:window onkeydown={onKeydown} />

<footer>
  <div class="now">
    {#if track}
      <div class="art"><Cover src={track.image} alt={track.album?.name ?? ""} /></div>
      <div class="meta">
        <div class="name">
          {#if track.album?.id}
            {@const albumId = track.album.id}
            <button class="link" onclick={() => router.push({ name: "album", id: albumId })}>{track.name}</button>
          {:else}
            {track.name}
          {/if}
        </div>
        <div class="artist muted">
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
        </div>
        {#if player.state.device_name}
          <div class="device" title="Playing on {player.state.device_name}">
            <Icon name="volume" size={12} /> {player.state.device_name}
          </div>
        {:else if player.state.elsewhere && !player.state.restoring}
          <button class="device" title="Move playback from the other device to this computer" onclick={() => api.playHere()}>
            <Icon name="volume" size={12} /> Play here
          </button>
        {/if}
      </div>
    {:else}
      <div class="muted idle">Nothing playing</div>
    {/if}
  </div>

  <div class="center">
    <div class="controls">
      <button class="ctl" title="Previous" disabled={!ready} onclick={() => api.prev()}>
        <Icon name="prev" />
      </button>
      <button class="ctl main" title={playing ? "Pause" : "Play"} disabled={!ready} onclick={() => api.toggle()}>
        <Icon name={playing ? "pause" : "play"} size={22} />
      </button>
      <button class="ctl" title="Next" disabled={!ready} onclick={() => api.next()}>
        <Icon name="next" />
      </button>
    </div>

    <div class="progress">
      <span class="time">{clock(shownPosition)}</span>
      <input
        type="range"
        min="0"
        max={duration || 1}
        value={shownPosition}
        disabled={!ready}
        style="--pct: {duration ? (shownPosition / duration) * 100 : 0}%"
        oninput={(e) => (scrubbing = Number(e.currentTarget.value))}
        onchange={commitSeek}
      />
      <span class="time">{clock(duration)}</span>
    </div>
  </div>

  <div class="volume-slot"><VolumeControl /></div>
</footer>

<style>
  footer {
    grid-column: 1 / -1;
    display: grid;
    grid-template-columns: 1.5fr minmax(320px, 2.5fr) 1fr;
    align-items: center;
    gap: 16px;
    height: 84px;
    padding: 0 18px;
    background: var(--surface);
    border-top: 1px solid var(--border);
  }

  .now {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .art {
    width: 56px;
    flex: none;
  }

  .meta {
    min-width: 0;
  }

  .name,
  .artist {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .name {
    font-weight: 600;
  }

  .artist {
    font-size: 13px;
  }

  /* Remote device being controlled, or the button to take playback back from one. */
  .device {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--accent);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  button.device:hover {
    text-decoration: underline;
  }

  .center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: 18px;
  }

  .ctl {
    display: grid;
    place-items: center;
    color: var(--text-2);
  }

  .ctl:hover:not(:disabled) {
    color: var(--text);
  }

  .ctl:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .ctl.main {
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: var(--text);
    color: var(--bg);
  }

  .ctl.main:hover:not(:disabled) {
    color: var(--bg);
    transform: scale(1.05);
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
  }

  .time {
    width: 40px;
    font-size: 12px;
    color: var(--text-3);
    font-variant-numeric: tabular-nums;
    text-align: center;
  }

  /* Slim slider with a filled track up to --pct. */
  input[type="range"] {
    flex: 1;
    height: 4px;
    appearance: none;
    border-radius: 2px;
    background: linear-gradient(to right, var(--text-2) var(--pct), var(--border) var(--pct));
  }

  input[type="range"]:hover:not(:disabled) {
    background: linear-gradient(to right, var(--accent) var(--pct), var(--border) var(--pct));
  }

  input[type="range"]::-webkit-slider-thumb {
    appearance: none;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--text);
    opacity: 0;
  }

  input[type="range"]:hover::-webkit-slider-thumb {
    opacity: 1;
  }

  .idle {
    font-size: 13px;
  }

  /* Phone layout: mini-player. Cover, title, prev/play/next; progress as a thin top edge. */
  :global(.compact) footer {
    position: relative;
    grid-template-columns: 1fr auto;
    gap: 12px;
    height: 64px;
    padding: 0 12px;
  }

  :global(.compact) .art {
    width: 44px;
  }

  :global(.compact) .center {
    gap: 0;
  }

  :global(.compact) .controls {
    gap: 12px;
  }

  :global(.compact) .time,
  :global(.compact) .volume-slot {
    display: none;
  }

  :global(.compact) .progress {
    position: absolute;
    top: -2px;
    left: 0;
    right: 0;
  }
</style>
