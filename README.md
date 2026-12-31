# spotify-player

Desktop Spotify client in Rust: browse saved albums and followed artists, search, save/remove, play.
Tauri 2 + Svelte UI, Spotify Soloist (official headless player) for audio, Spotify Web API for library and search.
Can also act as a remote control for any Spotify device instead of playing locally.

<img width="650" height="520" alt="image" src="https://github.com/user-attachments/assets/583aed42-2f07-4c5b-9d09-a327e8258fbb" />


**Personal use only.** Development Mode Spotify apps are capped at 5 users.

## Requirements

- Spotify **Premium** (Soloist keys, and Development Mode apps since Feb 2026)
- Apple Silicon Mac for local playback (Soloist ships no Intel Mac build); remote control works anywhere
- Rust (`rustup`), Node 22+, pnpm, Xcode command line tools

## One-time setup

1. Create an app at <https://developer.spotify.com/dashboard>
   - Redirect URI: `http://127.0.0.1:8888/callback`
   - API: Web API
2. Pick where audio plays (first launch, or Settings):
   - **This computer**: create a Soloist API key at <https://developer.spotify.com/dashboard/soloist>.
   - **Another Spotify device**: no key. The app remote-controls whatever Spotify device is active
     (phone, speaker, the Spotify desktop app).
3. Paste the client ID (and key) into the desktop app. Client ID and player go to
   `~/Library/Application Support/spotify-player/config.json` (`SPOTIFY_CLIENT_ID` overrides the ID);
   the key goes to Soloist's own store via `soloist setup-api-key` (stdin, never on a command line).
4. Soloist only: pair the player once. Open Spotify on your phone or computer (same network), open
   the device list and pick "Spotify Player (Rust)". Soloist remembers the session.

First launch opens a browser tab for the Web API login (refresh token kept in `refresh_token`, mode 600, in the data dir).

The app downloads Soloist from Spotify's CDN into the data dir (`bin/soloist`). Builds expire
after 90 days; an expired build is re-downloaded on the next start.

Soloist keeps running across app restarts (dev rebuilds, crashes), so playback continues; the app
reconnects to it. Quitting the app stops it; the next launch pulls the last session back, paused
at the same position, unless another device is playing. Volume is remembered (100% until changed). Soloist's log:
`soloist/soloist.log` in the data dir.

## Using the app

- **Queue** (default view): play history (last 50, any device), now playing, then the upcoming
  queue including autoplay, in one scrolling list.
- **Albums / Artists**: saved albums and followed artists, sorted by recent or name. A heart marks
  saved albums and followed artists elsewhere (artist pages, search, album header, queue,
  now-playing bar).
- **Search**: library hits first, then the catalog.
- **Play here** in the player bar moves playback back from another device, e.g. a phone.
- macOS Now Playing and media keys control playback. Window size and position are remembered.
- Narrow the window below 720px for the phone layout: bottom tabs and a mini-player.

| Shortcut | Action |
| --- | --- |
| `Space` | Play / pause |
| `1`–`4` or `⌘1`–`⌘4` | Queue, Albums, Artists, Search |
| `⌘L` | Focus search |
| `⌘R` | Refresh play history (also happens when the window gets focus) |

Bare keys are ignored while typing in a text field.

## Run

```sh
# Desktop app
cd apps/desktop
pnpm install
pnpm tauri dev

# CLI
cargo run -p cli -- search "ok computer"
cargo run -p cli -- play spotify:album:<id>
```

Build a `.app`: `pnpm tauri build` in `apps/desktop`.

Only one instance runs at a time: quit the installed app before `pnpm tauri dev`, or dev exits
and focuses the installed one.

## Architecture

```
apps/desktop (Tauri + Svelte)     apps/cli (clap)
            │                          │
            └────────────┬─────────────┘
                         ▼
crates/core      Core ─► Library · Catalog · Search · Playback services, domain types
                         │            Playback ─► dyn Player: SoloistPlayer | ConnectPlayer
                         │
         ┌───────────────┼────────────────┬──────────────────┐
         ▼               ▼                ▼                  ▼
crates/spotify-api   crates/engine            crates/store            crates/wiki
Web API (reqwest)    Soloist child process    SQLite (FTS5) +         Wikipedia bios
                     over local WebSocket     token file              via Wikidata
```

Each layer talks only to the one below. Apps never see HTTP, SQL or Soloist types.

- **Playback**: behind `trait Player` (`crates/core/src/player/`), picked in Settings.
  - `SoloistPlayer`: Soloist runs as a Spotify Connect device ("Spotify Player (Rust)"), controlled
    over its local WebSocket API. Starting an album at a given track goes through the Web API
    (`/me/player/play` with an offset). Your phone can control it too.
  - `ConnectPlayer`: no local audio. Commands go to the active device through the Web API; state
    is polled (`/me/player` every 2 s while playing, 5 s otherwise; position extrapolated between).
- **Library**: cached in SQLite; full sync on startup and via "Sync library".
- **Search**: local library hits (FTS5 prefix match) above catalog results; 10 per page (API limit).
- **Bios**: the Web API has none. Wikidata maps the Spotify artist id (P1902) or album id (P2205)
  to an English Wikipedia article; its lead paragraph shows on artist and album pages. Album ids
  are sparse there, so albums fall back to a title search among the artist's works. No key needed.

## Reading order for learning Rust

1. `crates/store/src/library.rs`: structs, enums, `Result`, `?`, tests
2. `crates/spotify-api/src/client.rs`: async/await, `Mutex`, loops with retry
3. `crates/core/src/library.rs`: generics with trait bounds (`decode_all`), iterators, error conversion with `From`
4. `crates/engine/src/`: child processes, WebSockets, channels, `tokio::spawn`, serde tagged enums (`protocol.rs`)
5. `crates/core/src/player/`: traits and trait objects (`Box<dyn Player>`), `async_trait`, `watch` channels
6. `apps/desktop/src-tauri/src/commands.rs`: lifetimes (`core<'a>`), `OnceCell`
