# CLAUDE.md

Facts and context the code doesn't show. Read README.md first (setup, architecture, run commands).

## Working on this project

- Personal app and a vehicle for learning Rust. Prefer idiomatic, readable Rust over clever.
- The user verifies every change in the running app (`pnpm tauri dev`). Don't claim a UI change
  works; say what was checked (tests, clippy, svelte-check) and that the app check is theirs.
- Commit/push only on "works, commit it" (and push). Commit messages: one short line.
- Scope: macOS (Apple Silicon) only until the user says otherwise. Don't add Windows/Android
  code, targets or binaries yet.
- Deferred, don't start unasked: album/artist notes, Windows build, Android, code signing,
  resume laptop queue.

## Checks before handing back

```sh
export PATH="$HOME/.cargo/bin:$PATH"     # cargo isn't on the tool shell's PATH
cargo clippy --workspace --all-targets   # only the known block v0.1.6 future-incompat note
cargo test --workspace
cd apps/desktop && pnpm check            # 0 errors, 0 warnings
```

Network tests are `#[ignore]` (`cargo test -p wiki -- --ignored`). Wikidata returns 429 on
bursts (retry-after ~30 s): run them sparingly.

## Spotify facts (verified, not obvious)

- librespot is dead (Spotify refuses audio keys). Soloist is the only local playback path.
- Soloist CDN: `https://soloist-builds.spotifycdn.com/soloist_release_<target>`:
  `osx_arm64.tar.gz`, `arm64.tar.gz` / `x86_64.tar.gz` (Linux), `windows_x86_64.zip`
  (exists, not wired in). No Intel Mac or Windows ARM build. Archive top level: `soloist`,
  CHANGELOG.md, THIRD_PARTY_LICENSES.txt. Expired build exits with code 10.
- Soloist WebSocket has no resume and `play` has no offset: a fresh Soloist restores the session
  paused, but bare `play` restarts at 0:00. Workaround in place: play, wait for Playing, seek.
  It also reports the restored position as ~0 (its log shows the real one), so we save our own on
  quit (`resume_point.rs`).
- Web API: no artist/album bios (hence Wikipedia), no custom data storage (playlists only,
  300-char descriptions). `/me/player` returns 204 with no device; commands return 404
  NO_ACTIVE_DEVICE when nothing is open.
- Search API ranks within a category, not across; section order is ours (`core/src/search.rs`).
- Development Mode apps need Premium and cap at 5 users.

## Wikipedia bios

Chain: Wikidata search `haswbstatement:P1902=<spotify artist id>` → `wbgetentities` enwiki
sitelink → en.wikipedia REST summary. Albums: `P2205` (Spotify album id) is sparse, so fall back
to title search scoped by performer (`P175`). MusicBrainz was tried and dropped (rejects generic
User-Agents). Keep the User-Agent generic: no names, emails or repo URLs.

## UI conventions

- Svelte 5 runes only. Shared state lives in `src/lib/*.svelte.ts` stores.
- Compact (phone) layout at ≤720px adds `html.compact`; components style it with
  `:global(.compact)`. Check both widths; the window minimum is 360×520.
- Grids keep ≥2 columns at minimum width. Buttons in headers are icon-only `.round-btn`.
- Light theme is the default.

## Future direction (discussed, not started)

### Resume laptop queue

Why: laptop is for work music, phone for the gym. Spotify has one session and queue per account,
so a phone takeover replaces the laptop's queue. The user is trying the single queue with
"Play here" first (since 2026-12-31); build this only if they miss it.

- On takeover (`PlayerState::elsewhere` turns true), save the laptop's current track, position and
  upcoming queue to disk. Offer "Resume laptop queue" next to "Play here".
- Replay with `PUT /me/player/play` using `uris` (a plain track list) + `position_ms`, not
  `context_uri`: keeps hand-queued songs and the same autoplay picks. Untested.
- Prove first: Soloist may report the phone's queue before `device_changed`, so the snapshot could
  be the wrong queue. Check the event order on a real takeover.
- Limits: replaces the phone's session (can't be saved for the phone); probably loses the album and
  autoplay headings; songs hand-queued on the phone may play first (no API to clear the queue).

### Android

Android would use the Spotify App Remote SDK through a Tauri Kotlin plugin as a third `Player`
implementation (Soloist doesn't run on Android; the Spotify app must stay installed). Spike it
before committing to it.
