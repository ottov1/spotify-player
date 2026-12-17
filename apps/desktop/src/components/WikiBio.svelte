<script lang="ts">
  // Wikipedia lead paragraph, 3 lines until expanded, with a link to the article.
  import { api, type Bio } from "../lib/api";

  let { bio }: { bio: Bio } = $props();

  let open = $state(false);
</script>

<section>
  <p class:clamped={!open}>{bio.summary}</p>
  <div class="links muted">
    <button class="link" onclick={() => (open = !open)}>{open ? "Less" : "More"}</button>
    · <button class="link" onclick={() => api.openUrl(bio.url)}>Wikipedia</button>
  </div>
</section>

<style>
  section {
    max-width: 72ch;
    margin: 20px 0 8px;
  }

  p {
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

  .links {
    font-size: 13px;
  }
</style>
