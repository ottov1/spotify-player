// Live player state from Rust events, with smooth position between 1s ticks.

import { api, type PlayerState } from "./api";
import { history } from "./history.svelte";

/** UI refresh rate for the progress bar. */
const TICK_MS = 250;

class Player {
  state = $state<PlayerState>({
    device: "starting",
    status: "stopped",
    track: null,
    position_ms: 0,
    volume: 100,
    queue: [],
    error: null,
  });

  /** Position extrapolated from the last event while playing. */
  position = $state(0);

  #receivedAt = 0;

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
    this.position = s.position_ms;
    this.#receivedAt = performance.now();
  }

  #tick() {
    if (this.state.status !== "playing") return;

    const elapsed = performance.now() - this.#receivedAt;
    const duration = this.state.track?.duration_ms ?? 0;
    this.position = Math.min(this.state.position_ms + elapsed, duration);
  }
}

export const player = new Player();
