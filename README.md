# spotify-player

Desktop Spotify client in Rust: browse saved albums and followed artists, search, save/remove, play.
Tauri 2 + Svelte UI, librespot for audio, Spotify Web API for library and search.

**Personal use only.** librespot is unofficial and against Spotify's ToS; Spotify can break it at any time.

## Requirements

- Spotify **Premium** (streaming, and Development Mode apps since Feb 2026)
- Rust (`rustup`), Node 22+, pnpm, Xcode command line tools

## One-time setup

1. Create an app at <https://developer.spotify.com/dashboard>
   - Redirect URI: `http://127.0.0.1:8888/callback`
   - API: Web API
2. Put its client ID in `~/Library/Application Support/spotify-player/config.json`:
   ```json
   { "client_id": "your-client-id" }
   ```
   or export `SPOTIFY_CLIENT_ID`.

First launch opens two browser tabs: Web API login, then player login. Both are remembered afterwards
(refresh token in Keychain, player credentials in the app data dir).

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

## Architecture

```
apps/desktop (Tauri + Svelte)     apps/cli (clap)
            │                          │
            └────────────┬─────────────┘
                         ▼
crates/core      Core ─► Library · Catalog · Search · Playback services, domain types
                         │
         ┌───────────────┼────────────────┐
         ▼               ▼                ▼
crates/spotify-api   crates/engine     crates/store
Web API (reqwest)    librespot          SQLite (FTS5) + Keychain
```

Each layer talks only to the one below. Apps never see HTTP, SQL or librespot types.

- **Playback**: the app is a Spotify Connect device ("Spotify Player (Rust)"). Albums play as a
  context, so autoplay continues when they end. Your phone can control it too.
- **Library**: cached in SQLite; full sync on startup and via "Sync library".
- **Search**: local library hits (FTS5 prefix match) above catalog results; 10 per page (API limit).

## Reading order for learning Rust

1. `crates/store/src/library.rs`: structs, enums, `Result`, `?`, tests
2. `crates/spotify-api/src/client.rs`: async/await, `Mutex`, loops with retry
3. `crates/core/src/library.rs`: generics with trait bounds (`decode_all`), iterators, error conversion with `From`
4. `crates/engine/src/lib.rs`: channels, `tokio::spawn`, working with a big external crate
5. `apps/desktop/src-tauri/src/commands.rs`: lifetimes (`core<'a>`), `OnceCell`
