// Library lists, loaded once and refreshed after sync or save/remove.

import { api, type Album, type Artist } from "./api";

class Library {
  albums = $state<Album[]>([]);
  artists = $state<Artist[]>([]);
  loading = $state(false);
  syncing = $state(false);
  error = $state<string | null>(null);

  async load() {
    this.loading = true;
    this.error = null;
    try {
      [this.albums, this.artists] = await Promise.all([api.libraryAlbums(), api.libraryArtists()]);
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loading = false;
    }
  }

  /** Full re-download from Spotify, then reload from cache. */
  async sync() {
    if (this.syncing) return;

    this.syncing = true;
    try {
      await api.librarySync();
      await this.load();
    } catch (e) {
      this.error = String(e);
    } finally {
      this.syncing = false;
    }
  }

  /** Save/follow or remove/unfollow, then refresh lists. Returns the new saved state. */
  async setSaved(uri: string, saved: boolean): Promise<boolean> {
    await (saved ? api.save(uri) : api.remove(uri));
    await this.load();
    return saved;
  }
}

export const library = new Library();
