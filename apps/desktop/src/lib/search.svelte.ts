// Lets any component ask the search view to focus its box (⌘L).

class SearchFocus {
  /** Bumped per request; the search view focuses on change. */
  requests = $state(0);

  request() {
    this.requests++;
  }
}

export const searchFocus = new SearchFocus();
