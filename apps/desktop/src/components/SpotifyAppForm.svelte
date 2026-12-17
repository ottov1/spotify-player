<script lang="ts">
  import { onMount } from "svelte";
  import { api, type PlayerKind, type SpotifyApp } from "../lib/api";

  const DASHBOARD_URL = "https://developer.spotify.com/dashboard";
  const SOLOIST_KEYS_URL = "https://developer.spotify.com/dashboard/soloist";

  let { onsaved }: { onsaved?: () => void } = $props();

  let app = $state<SpotifyApp | null>(null);
  let clientId = $state("");
  let playerKey = $state("");
  let player = $state<PlayerKind>("soloist");
  let saving = $state(false);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      app = await api.spotifyApp();
      clientId = app.client_id ?? "";
      player = app.player;
    } catch (e) {
      error = String(e);
    }
  });

  // Soloist needs its key once; afterwards an empty field keeps the saved one.
  const keyReady = $derived(player === "connect" || app?.player_key_set || playerKey.trim() !== "");
  const canSave = $derived(clientId.trim() !== "" && keyReady);

  // Backend validates; a restart may follow when a session is already running.
  async function save(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    error = null;
    try {
      const key = player === "soloist" ? playerKey.trim() || null : null;
      await api.saveSetup(clientId, player, key);
      onsaved?.();
    } catch (err) {
      error = String(err);
    } finally {
      saving = false;
    }
  }
</script>

<form onsubmit={save}>
  <ol>
    <li>
      Create an app in the
      <button type="button" class="link" onclick={() => api.openUrl(DASHBOARD_URL)}>Spotify developer dashboard</button>.
    </li>
    <li>Redirect URI: <code>{app?.redirect_uri ?? "…"}</code></li>
    <li>APIs used: <strong>Web API</strong>.</li>
    <li>Paste its client ID:</li>
  </ol>

  <!-- svelte-ignore a11y_autofocus -->
  <input
    class="field"
    bind:value={clientId}
    placeholder="32-character client ID"
    spellcheck="false"
    autocomplete="off"
    autofocus
  />

  <ol start="5">
    <li>Play on:</li>
  </ol>

  <div class="choices">
    <label class="choice" class:selected={player === "soloist"} class:disabled={!app?.soloist_supported}>
      <input type="radio" bind:group={player} value="soloist" disabled={!app?.soloist_supported} />
      <span>
        <strong>This computer</strong>
        <span class="muted">
          {app?.soloist_supported === false ? "Not available on this computer" : "Spotify Soloist, needs a player key"}
        </span>
      </span>
    </label>
    <label class="choice" class:selected={player === "connect"}>
      <input type="radio" bind:group={player} value="connect" />
      <span>
        <strong>Another Spotify device</strong>
        <span class="muted">Remote control of your phone, speaker or the Spotify app</span>
      </span>
    </label>
  </div>

  {#if player === "soloist"}
  <ol start="6">
    <li>
      Create a player key on the
      <button type="button" class="link" onclick={() => api.openUrl(SOLOIST_KEYS_URL)}>Soloist page</button>
      and paste it:
    </li>
  </ol>

  <input
    class="field"
    type="password"
    bind:value={playerKey}
    placeholder={app?.player_key_set ? "Saved — paste a new key to replace it" : "Soloist API key"}
    spellcheck="false"
    autocomplete="off"
  />
  {/if}

  {#if error}
    <p class="error">{error}</p>
  {/if}

  <div class="actions">
    <button class="pill primary" type="submit" disabled={saving || !canSave}>
      {saving ? "Saving… (first time downloads the player)" : "Save & connect"}
    </button>
    {#if app?.client_id}
      <span class="muted">Changing it restarts the app.</span>
    {/if}
  </div>
</form>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 520px;
    text-align: left;
  }

  ol {
    margin: 0;
    padding-left: 20px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .link {
    color: var(--accent);
    text-decoration: underline;
  }

  code {
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--surface-2);
    user-select: all;
  }

  input.field {
    height: 42px;
    padding: 0 14px;
    border-radius: 8px;
    border: 1px solid var(--border);
    background: var(--surface);
    font-family: ui-monospace, "SF Mono", monospace;
    user-select: text;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .choices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .choice {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 14px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--surface);
    cursor: pointer;
  }

  .choice.selected {
    border-color: var(--accent);
  }

  .choice.disabled {
    opacity: 0.5;
    cursor: default;
  }

  .choice > span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .choice .muted {
    font-size: 13px;
  }

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
