<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./components/Icon.svelte";
  import NowPlayingBar from "./components/NowPlayingBar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import SpotifyAppForm from "./components/SpotifyAppForm.svelte";
  import { api } from "./lib/api";
  import { history } from "./lib/history.svelte";
  import { library } from "./lib/library.svelte";
  import { player } from "./lib/player.svelte";
  import { router } from "./lib/router.svelte";
  import AlbumView from "./views/AlbumView.svelte";
  import AlbumsView from "./views/AlbumsView.svelte";
  import ArtistView from "./views/ArtistView.svelte";
  import ArtistsView from "./views/ArtistsView.svelte";
  import SearchView from "./views/SearchView.svelte";
  import QueueView from "./views/QueueView.svelte";
  import SettingsView from "./views/SettingsView.svelte";

  type Boot =
    | { phase: "setup" }
    | { phase: "starting" }
    | { phase: "ready" }
    | { phase: "failed"; error: string };
  let boot = $state<Boot>({ phase: "starting" });
  let deviceName = $state("");

  // Missing client ID or player key → setup screen, else connect.
  onMount(async () => {
    try {
      const app = await api.spotifyApp();
      deviceName = app.device_name;
      if (!app.client_id || !app.player_key_set) {
        boot = { phase: "setup" };
        return;
      }
      await start();
    } catch (e) {
      boot = { phase: "failed", error: String(e) };
    }
  });

  // Login (browser on first run) → player events → cached library → background sync.
  async function start() {
    boot = { phase: "starting" };
    try {
      await api.init();
      await player.start();
      // Queue is the start view and stays hidden until history arrives: fetch it first.
      history.refresh();
      boot = { phase: "ready" };
      await library.load();
      library.sync();
    } catch (e) {
      boot = { phase: "failed", error: String(e) };
    }
  }

  let main: HTMLElement | undefined = $state();

  // New page → scroll to top.
  $effect(() => {
    void router.current;
    main?.scrollTo({ top: 0 });
  });
</script>

{#if boot.phase === "setup"}
  <div class="splash">
    <h1>Connect your Spotify app</h1>
    <p class="muted">One-time setup. Needs Spotify Premium.</p>
    <SpotifyAppForm onsaved={start} />
  </div>
{:else if boot.phase === "starting"}
  <div class="splash">
    <h1>Connecting to Spotify…</h1>
    <p class="muted">First run: finish logging in in your browser.</p>
    <button class="pill" onclick={() => (boot = { phase: "setup" })}>Change client ID</button>
  </div>
{:else if boot.phase === "failed"}
  <div class="splash">
    <h1>Couldn't start</h1>
    <p class="error">{boot.error}</p>
    <button class="pill" onclick={() => (boot = { phase: "setup" })}>Change client ID</button>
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

      {#if player.state.device === "unpaired"}
        <p class="notice">
          <strong>Pair the player once:</strong> open Spotify on your phone or computer (same network), tap the
          devices icon and pick <strong>{deviceName}</strong>.
        </p>
      {:else if player.state.device === "offline"}
        <p class="notice error">Player stopped: {player.state.error}. Restart the app.</p>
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
      {:else if router.current.name === "queue"}
        <QueueView />
      {:else if router.current.name === "settings"}
        <SettingsView />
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

  .notice {
    margin: 0 0 20px;
    padding: 12px 16px;
    border-radius: 8px;
    background: var(--surface);
    border: 1px solid var(--border);
  }

  .splash :global(form) {
    margin-top: 16px;
  }
</style>
