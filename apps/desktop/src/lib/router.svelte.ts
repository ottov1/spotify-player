// Minimal in-memory router: a stack of views with back navigation.

export type Route =
  | { name: "search" }
  | { name: "albums" }
  | { name: "artists" }
  | { name: "queue" }
  | { name: "settings" }
  | { name: "album"; id: string }
  | { name: "artist"; id: string };

class Router {
  /** Opens on the queue: what's playing and what's next. */
  stack = $state<Route[]>([{ name: "queue" }]);

  current = $derived(this.stack[this.stack.length - 1]);
  canGoBack = $derived(this.stack.length > 1);

  /** Drill down (album, artist pages). */
  push(route: Route) {
    this.stack.push(route);
  }

  /** Sidebar sections reset history. */
  root(route: Route) {
    this.stack = [route];
  }

  back() {
    if (!this.canGoBack) return;
    this.stack.pop();
  }
}

export const router = new Router();
