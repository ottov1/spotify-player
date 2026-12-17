// Desktop vs. phone-style layout, by window width. Also marks <html class="compact">
// so component styles can adapt with `:global(.compact) …`.
//
//   wide:    sidebar │ content          narrow:  content
//            ────────┴──────────                 mini-player
//            now-playing bar                     tab bar

/** At or below this width the UI switches to the phone layout. */
const COMPACT_MAX_WIDTH = 720;
const COMPACT_CLASS = "compact";

class Layout {
  #query = window.matchMedia(`(max-width: ${COMPACT_MAX_WIDTH}px)`);
  compact = $state(this.#query.matches);

  constructor() {
    this.#apply();
    this.#query.addEventListener("change", (e) => {
      this.compact = e.matches;
      this.#apply();
    });
  }

  #apply() {
    document.documentElement.classList.toggle(COMPACT_CLASS, this.compact);
  }
}

export const layout = new Layout();
