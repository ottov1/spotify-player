<script lang="ts">
  // Square (or round, for artists) artwork with a neutral placeholder.
  let { src, alt, round = false }: { src: string | null; alt: string; round?: boolean } = $props();
</script>

<div class="cover" class:round>
  {#if src}
    <img {src} {alt} loading="lazy" draggable="false" />
  {:else}
    <div class="placeholder-art"></div>
  {/if}
</div>

<style>
  .cover {
    aspect-ratio: 1;
    width: 100%;
    border-radius: 6px;
    overflow: hidden;
    box-shadow: var(--shadow);
    background: var(--surface-2);
  }

  .cover.round {
    border-radius: 50%;
  }

  img,
  .placeholder-art {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
