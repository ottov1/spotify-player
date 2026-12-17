<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import SpotifyAppForm from "../components/SpotifyAppForm.svelte";
  import { library } from "../lib/library.svelte";
  import { theme } from "../lib/theme.svelte";
</script>

<h1>Settings</h1>

<h2 class="section-title">Spotify app</h2>
<SpotifyAppForm />

<!-- Also in the sidebar; here for the phone layout, which has none. -->
<h2 class="section-title">Library</h2>
<button class="pill" disabled={library.syncing} onclick={() => library.sync()}>
  <Icon name="sync" size={16} />
  {library.syncing ? "Syncing…" : "Sync library"}
</button>

<h2 class="section-title">Appearance</h2>
<button class="pill" onclick={() => theme.toggle()}>
  <Icon name={theme.current === "light" ? "moon" : "sun"} size={16} />
  {theme.current === "light" ? "Dark mode" : "Light mode"}
</button>

<style>
  h1 {
    font-size: 30px;
    margin-bottom: 8px;
  }
</style>
