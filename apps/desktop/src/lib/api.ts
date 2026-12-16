// Typed bridge to the Rust commands in src-tauri/src/commands.rs.
// Types mirror crates/core/src/domain.rs.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface ArtistRef {
  id: string;
  uri: string;
  name: string;
}

export interface Album {
  id: string;
  uri: string;
  name: string;
  artists: ArtistRef[];
  year: string;
  image: string | null;
  total_tracks: number;
  album_type: string;
}

export interface Artist {
  id: string;
  uri: string;
  name: string;
  image: string | null;
  genres: string[];
}

export interface AlbumRef {
  id: string;
  uri: string;
  name: string;
  image: string | null;
}

export interface Track {
  id: string;
  uri: string;
  name: string;
  artists: ArtistRef[];
  duration_ms: number;
  number: number;
  disc: number;
  album: AlbumRef;
}

export interface AlbumDetail {
  album: Album;
  tracks: Track[];
  saved: boolean;
}

export interface ArtistDetail {
  artist: Artist;
  albums: Album[];
  followed: boolean;
}

export type ItemKind = "album" | "artist";

export interface LibraryHit {
  kind: ItemKind;
  id: string;
  uri: string;
  name: string;
  subtitle: string;
  image: string | null;
}

export interface SearchResults {
  library: LibraryHit[];
  artists: Artist[];
  albums: Album[];
  tracks: Track[];
  next_offset: number | null;
}

export type PlayStatus = "stopped" | "loading" | "playing" | "paused";

export interface NowPlaying {
  uri: string;
  name: string;
  artists: string[];
  album: string;
  image: string | null;
  duration_ms: number;
}

export interface PlayerState {
  status: PlayStatus;
  track: NowPlaying | null;
  position_ms: number;
  volume: number;
}

const PLAYER_STATE_EVENT = "player-state";

export const api = {
  init: () => invoke<void>("init"),

  libraryAlbums: () => invoke<Album[]>("library_albums"),
  libraryArtists: () => invoke<Artist[]>("library_artists"),
  librarySync: () => invoke<void>("library_sync"),

  album: (id: string) => invoke<AlbumDetail>("album", { id }),
  artist: (id: string) => invoke<ArtistDetail>("artist", { id }),
  search: (query: string, offset: number) => invoke<SearchResults>("search", { query, offset }),

  save: (uri: string) => invoke<void>("save", { uri }),
  remove: (uri: string) => invoke<void>("remove", { uri }),

  playAlbum: (uri: string) => invoke<void>("play_album", { uri }),
  playTrack: (track: Track) => invoke<void>("play_track", { track }),
  toggle: () => invoke<void>("toggle"),
  next: () => invoke<void>("next"),
  prev: () => invoke<void>("prev"),
  seek: (positionMs: number) => invoke<void>("seek", { positionMs }),
  setVolume: (percent: number) => invoke<void>("set_volume", { percent }),
  playerState: () => invoke<PlayerState>("player_state"),

  onPlayerState: (cb: (s: PlayerState) => void): Promise<UnlistenFn> =>
    listen<PlayerState>(PLAYER_STATE_EVENT, (e) => cb(e.payload)),
};

export function artistNames(artists: ArtistRef[]): string {
  return artists.map((a) => a.name).join(", ");
}

const MS_PER_SEC = 1000;
const SECS_PER_MIN = 60;

/** 215000 → "3:35" */
export function clock(ms: number): string {
  const secs = Math.floor(ms / MS_PER_SEC);
  const rest = String(secs % SECS_PER_MIN).padStart(2, "0");
  return `${Math.floor(secs / SECS_PER_MIN)}:${rest}`;
}
