// Typed bridge to the Rust commands in src-tauri/src/commands.rs.
// Types mirror crates/core/src/domain.rs.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";

/** Used by "Search web" buttons; the query is appended URL-encoded. */
const WEB_SEARCH_URL = "https://www.google.com/search?q=";

/** Where audio plays: Soloist on this computer, or remote control of any Spotify device. */
export type PlayerKind = "soloist" | "connect";

export interface SpotifyApp {
  client_id: string | null;
  redirect_uri: string;
  player: PlayerKind;
  /** False where Spotify ships no Soloist build (e.g. Intel Macs). */
  soloist_supported: boolean;
  player_key_set: boolean;
  device_name: string;
}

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

/** Wikipedia lead paragraph of an artist or album; `url` is the article (credit the source). */
export interface Bio {
  summary: string;
  url: string;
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
  /** Catalog sections, closest match to the query first. */
  sections: SearchSection[];
  next_offset: number | null;
}

export type SearchSection = "tracks" | "artists" | "albums";

export type PlayStatus = "stopped" | "loading" | "playing" | "paused";

/** Why a track is queued: rest of the album, added by you, or Spotify's autoplay picks. */
/** "upcoming": source not reported (remote control). */
export type QueueSource = "context" | "queue" | "autoplay" | "upcoming";

export interface QueueItem {
  uid: string;
  source: QueueSource;
  track: NowPlaying;
}

/** A finished track; `played_at` is ISO-8601 UTC. */
export interface HistoryItem {
  played_at: string;
  track: NowPlaying;
}

/** The local Soloist device. "unpaired" until picked once in a Spotify app. */
export type DeviceStatus = "starting" | "unpaired" | "ready" | "offline";

/** Artist or album of the playing track; id null when the player didn't say. */
export interface PlayingRef {
  id: string | null;
  name: string;
}

export interface NowPlaying {
  uri: string;
  name: string;
  artists: PlayingRef[];
  album: PlayingRef | null;
  image: string | null;
  duration_ms: number;
}

export interface PlayerState {
  device: DeviceStatus;
  /** Remote device being controlled, e.g. "Kitchen speaker"; null for the local player. */
  device_name: string | null;
  /** Local player only: another device (e.g. a phone) has playback. */
  elsewhere: boolean;
  /** The last session is still being restored after a start: commands aren't safe yet. */
  restoring: boolean;
  status: PlayStatus;
  track: NowPlaying | null;
  /** Position at `position_at_ms`; extrapolate with `position_speed`. */
  position_ms: number;
  /** Unix epoch ms when `position_ms` was measured. */
  position_at_ms: number;
  /** 1 while playing, 0 while paused. */
  position_speed: number;
  volume: number;
  /** Upcoming tracks after the current one, in play order. */
  queue: QueueItem[];
  error: string | null;
}

const PLAYER_STATE_EVENT = "player-state";

export const api = {
  init: () => invoke<void>("init"),
  spotifyApp: () => invoke<SpotifyApp>("spotify_app"),
  /** Null key keeps the saved one. Restarts the app when a session already started. */
  saveSetup: (clientId: string, player: PlayerKind, playerKey: string | null) =>
    invoke<void>("save_setup", { clientId, player, playerKey }),
  openUrl: (url: string) => openUrl(url),

  libraryAlbums: () => invoke<Album[]>("library_albums"),
  libraryArtists: () => invoke<Artist[]>("library_artists"),
  librarySync: () => invoke<void>("library_sync"),

  album: (id: string) => invoke<AlbumDetail>("album", { id }),
  artist: (id: string) => invoke<ArtistDetail>("artist", { id }),
  artistBio: (id: string) => invoke<Bio | null>("artist_bio", { id }),
  albumBio: (id: string, name: string, artistId: string | null) =>
    invoke<Bio | null>("album_bio", { id, name, artistId }),
  /** Opens a web search for `query` in the browser. */
  searchWeb: (query: string) => openUrl(WEB_SEARCH_URL + encodeURIComponent(query)),
  search: (query: string, offset: number) => invoke<SearchResults>("search", { query, offset }),

  save: (uri: string) => invoke<void>("save", { uri }),
  remove: (uri: string) => invoke<void>("remove", { uri }),

  playAlbum: (uri: string) => invoke<void>("play_album", { uri }),
  playTrack: (track: Track) => invoke<void>("play_track", { track }),
  /** Moves playback from another device to this computer. */
  playHere: () => invoke<void>("play_here"),
  toggle: () => invoke<void>("toggle"),
  next: () => invoke<void>("next"),
  prev: () => invoke<void>("prev"),
  seek: (positionMs: number) => invoke<void>("seek", { positionMs }),
  setVolume: (percent: number) => invoke<void>("set_volume", { percent }),
  playerState: () => invoke<PlayerState>("player_state"),
  /** Newest first, last 50, any device. */
  history: () => invoke<HistoryItem[]>("history"),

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
