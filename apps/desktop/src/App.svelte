<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./components/Icon.svelte";
  import NowPlayingBar from "./components/NowPlayingBar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import { api } from "./lib/api";
  import { library } from "./lib/library.svelte";
  import { player } from "./lib/player.svelte";
  import { router } from "./lib/router.svelte";
  import AlbumView from "./views/AlbumView.svelte";
  import AlbumsView from "./views/AlbumsView.svelte";
  import ArtistView from "./views/ArtistView.svelte";
  import ArtistsView from "./views/ArtistsView.svelte";
  import SearchView from "./views/SearchView.svelte";

  type Boot = { phase: "starting" } | { phase: "ready" } | { phase: "failed"; error: string };
  let boot = $state<Boot>({ phase: "starting" });

  // Login (browser on first run) → player events → cached library → background sync.
  onMount(async () => {
    try {
      await api.init();
      await player.start();
      boot = { phase: "ready" };
      await library.load();
      library.sync();
    } catch (e) {
      boot = { phase: "failed", error: String(e) };
    }
  });

  let main: HTMLElement | undefined = $state();

  // New page → scroll to top.
  $effect(() => {
    void router.current;
    main?.scrollTo({ top: 0 });
  });
</script>

{#if boot.phase === "starting"}
  <div class="splash">
    <h1>Connecting to Spotify…</h1>
    <p class="muted">First run: finish logging in in your browser (two tabs: library, then player).</p>
  </div>
{:else if boot.phase === "failed"}
  <div class="splash">
    <h1>Couldn't start</h1>
    <p class="error">{boot.error}</p>
    <p class="muted">Check the README for the one-time Spotify app setup.</p>
  </div>
{:else}
  <div class="shell">
    <Sidebar />

    <main bind:this={main}>
      {#if router.canGoBack}
        <button class="back" onclick={() => router.back()} title="Back">
          <Icon name="back" />
        </button>
      {/if}

      {#if library.error}
        <p class="error">{library.error}</p>
      {/if}

      {#if router.current.name === "search"}
        <SearchView />
      {:else if router.current.name === "albums"}
        <AlbumsView />
      {:else if router.current.name === "artists"}
        <ArtistsView />
      {:else if router.current.name === "album"}
        <AlbumView id={router.current.id} />
      {:else if router.current.name === "artist"}
        <ArtistView id={router.current.id} />
      {/if}
    </main>

    <NowPlayingBar />
  </div>
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: 220px 1fr;
    grid-template-rows: 1fr auto;
    height: 100%;
  }

  main {
    overflow-y: auto;
    padding: 28px 36px 40px;
    min-width: 0;
  }

  .back {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    margin-bottom: 16px;
    border-radius: 50%;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .back:hover {
    background: var(--surface-2);
  }

  .splash {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 40px;
    text-align: center;
  }

  .splash h1 {
    font-size: 24px;
  }
</style>
