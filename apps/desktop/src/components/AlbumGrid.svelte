<script lang="ts">
  import { api, artistNames, type Album } from "../lib/api";
  import { router } from "../lib/router.svelte";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";

  let { albums, subtitle = "artists" }: { albums: Album[]; subtitle?: "artists" | "year" } = $props();

  function caption(a: Album): string {
    return subtitle === "year" ? [a.year, a.album_type].filter(Boolean).join(" · ") : artistNames(a.artists);
  }
</script>

<div class="grid">
  {#each albums as album (album.uri)}
    <div class="tile" role="button" tabindex="0"
      onclick={() => router.push({ name: "album", id: album.id })}
      onkeydown={(e) => e.key === "Enter" && router.push({ name: "album", id: album.id })}
    >
      <div class="art">
        <Cover src={album.image} alt={album.name} />
        <button
          class="play"
          title="Play"
          onclick={(e) => {
            e.stopPropagation();
            api.playAlbum(album.uri);
          }}
        >
          <Icon name="play" size={18} />
        </button>
      </div>
      <div class="name" title={album.name}>{album.name}</div>
      <div class="sub muted">{caption(album)}</div>
    </div>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(160px, 1fr));
    gap: 22px 18px;
  }

  .tile {
    min-width: 0;
    padding: 8px;
    margin: -8px;
    border-radius: 10px;
    cursor: pointer;
  }

  .tile:hover {
    background: var(--hover);
  }

  .art {
    position: relative;
    margin-bottom: 8px;
  }

  .play {
    position: absolute;
    right: 8px;
    bottom: 8px;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--accent);
    color: var(--accent-text);
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.25);
    opacity: 0;
    transform: translateY(4px);
    transition: opacity 0.15s, transform 0.15s;
  }

  .tile:hover .play,
  .play:focus-visible {
    opacity: 1;
    transform: none;
  }

  .name {
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .sub {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
