<script lang="ts">
  import { api, artistNames, type Album } from "../lib/api";
  import { router } from "../lib/router.svelte";
  import Cover from "./Cover.svelte";
  import Icon from "./Icon.svelte";
  import LikedMark from "./LikedMark.svelte";

  // marks: "hide" where every album is saved anyway (library view).
  let {
    albums,
    subtitle = "artists",
    marks = "show",
  }: { albums: Album[]; subtitle?: "artists" | "year"; marks?: "show" | "hide" } = $props();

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
      <div class="name" title={album.name}>
        <span class="title">{album.name}</span>
        {#if marks === "show"}<LikedMark kind="album" id={album.id} />{/if}
      </div>
      <div class="sub muted">{caption(album)}</div>
    </div>
  {/each}
</div>

<style>
  .grid {
    display: grid;
    /* Tiles of 160px+, but never fewer than 2 per row (narrow windows shrink the tiles). */
    --gap: 18px;
    grid-template-columns: repeat(auto-fill, minmax(min(160px, calc((100% - var(--gap)) / 2)), 1fr));
    gap: 22px var(--gap);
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
    display: flex;
    align-items: center;
    font-weight: 600;
  }

  .title {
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
