// Live player state from Rust events, with smooth position between them.
// Position is an anchor (value + wall-clock time + speed), so a reloaded page
// computes the right position from a state fetched long after the last event.

import { api, type PlayerState } from "./api";
import { history } from "./history.svelte";

/** UI refresh rate for the progress bar. */
const TICK_MS = 250;

class Player {
  state = $state<PlayerState>({
    device: "starting",
    device_name: null,
    elsewhere: false,
    restoring: false,
    status: "stopped",
    track: null,
    position_ms: 0,
    position_at_ms: 0,
    position_speed: 0,
    volume: 100,
    queue: [],
    error: null,
  });

  /** Position extrapolated from the anchor, refreshed every tick. */
  position = $state(0);

  async start() {
    this.#apply(await api.playerState());
    await api.onPlayerState((s) => this.#apply(s));
    setInterval(() => this.#tick(), TICK_MS);
  }

  #apply(s: PlayerState) {
    // The track that just ended moves into history right away.
    const previous = this.state.track;
    if (previous && previous.uri !== s.track?.uri) history.trackEnded(previous);

    this.state = s;
    this.position = positionNow(s);
  }

  #tick() {
    if (this.state.position_speed === 0) return;
    this.position = positionNow(this.state);
  }
}

/** `pos + (now - at) * speed`, capped at the track length. */
function positionNow(s: PlayerState): number {
  const elapsed = Math.max(0, Date.now() - s.position_at_ms);
  const position = s.position_ms + elapsed * s.position_speed;
  const duration = s.track?.duration_ms ?? 0;
  return duration > 0 ? Math.min(position, duration) : position;
}

export const player = new Player();
