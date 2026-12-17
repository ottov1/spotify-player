<script lang="ts">
  import { onMount } from "svelte";
  import { api, type SpotifyApp } from "../lib/api";

  const DASHBOARD_URL = "https://developer.spotify.com/dashboard";
  const SOLOIST_KEYS_URL = "https://developer.spotify.com/dashboard/soloist";

  let { onsaved }: { onsaved?: () => void } = $props();

  let app = $state<SpotifyApp | null>(null);
  let clientId = $state("");
  let playerKey = $state("");
  let saving = $state(false);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      app = await api.spotifyApp();
      clientId = app.client_id ?? "";
    } catch (e) {
      error = String(e);
    }
  });

  // A key is needed once; afterwards an empty field keeps the saved one.
  const canSave = $derived(clientId.trim() !== "" && (app?.player_key_set || playerKey.trim() !== ""));

  // Backend validates; a restart may follow when a session is already running.
  async function save(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    error = null;
    try {
      await api.saveSetup(clientId, playerKey.trim() || null);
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
    bind:value={clientId}
    placeholder="32-character client ID"
    spellcheck="false"
    autocomplete="off"
    autofocus
  />

  <ol start="5">
    <li>
      Create a player key on the
      <button type="button" class="link" onclick={() => api.openUrl(SOLOIST_KEYS_URL)}>Soloist page</button>
      and paste it:
    </li>
  </ol>

  <input
    type="password"
    bind:value={playerKey}
    placeholder={app?.player_key_set ? "Saved — paste a new key to replace it" : "Soloist API key"}
    spellcheck="false"
    autocomplete="off"
  />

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

  input {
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

  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
