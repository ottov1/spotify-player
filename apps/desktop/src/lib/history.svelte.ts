// Played tracks: Spotify's recently-played list, plus tracks that just ended
// and haven't reached Spotify's list yet (it lags; a track counts after ~30 s).
//
//   track ends ──► add locally now ──► refetch after a few seconds ──► merge
//   window focus / ⌘R ──► refetch: picks up what other devices played

import { api, type HistoryItem, type NowPlaying } from "./api";

/** Gives Spotify time to record the track that just ended. */
const REFRESH_DELAY_MS = 5000;

/** Switching windows back and forth refetches at most this often. */
const STALE_AFTER_MS = 30_000;

/** Spotify returns at most 50. */
const MAX_ITEMS = 50;

class History {
  /** Newest first. */
  items = $state<HistoryItem[]>([]);
  error = $state<string | null>(null);
  /** True after the first fetch finished, even if it failed. */
  loaded = $state(false);

  #refreshTimer: ReturnType<typeof setTimeout> | undefined;
  #refreshedAt = 0;

  /** Skipped if the last fetch is recent, so it is cheap to call on every window focus. */
  async refreshIfStale() {
    if (Date.now() - this.#refreshedAt < STALE_AFTER_MS) return;
    await this.refresh();
  }

  async refresh() {
    this.#refreshedAt = Date.now();
    try {
      const fresh = await api.history();
      this.items = merge(fresh, this.items);
      this.error = null;
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loaded = true;
    }
  }

  trackEnded(track: NowPlaying) {
    const item = { played_at: new Date().toISOString(), track };
    this.items = [item, ...this.items].slice(0, MAX_ITEMS);

    clearTimeout(this.#refreshTimer);
    this.#refreshTimer = setTimeout(() => this.refresh(), REFRESH_DELAY_MS);
  }
}

/** Spotify's list wins; local entries survive only if newer than its newest one. */
function merge(fresh: HistoryItem[], local: HistoryItem[]): HistoryItem[] {
  const newest = fresh[0]?.played_at ?? "";
  const pending = local.filter((i) => i.played_at > newest && i.track.uri !== fresh[0]?.track.uri);
  return [...pending, ...fresh].slice(0, MAX_ITEMS);
}

export const history = new History();
