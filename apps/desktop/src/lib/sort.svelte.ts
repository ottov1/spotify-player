// Sort order of the library grids. One per grid; the choice persists across launches.

export type SortMode = "recent" | "name";

const LABELS: Record<SortMode, string> = { recent: "recent", name: "by name" };

/** Ignores case and accents: "Ásgeir" sorts with "Asgeir". */
const collator = new Intl.Collator(undefined, { sensitivity: "base", numeric: true });

export class SortStore {
  mode = $state<SortMode>("recent");
  #storageKey: string;

  constructor(storageKey: string, fallback: SortMode) {
    this.#storageKey = storageKey;
    this.mode = load(storageKey) ?? fallback;
  }

  get label(): string {
    return LABELS[this.mode];
  }

  /** The mode `toggle` switches to. */
  get other(): SortMode {
    return this.mode === "recent" ? "name" : "recent";
  }

  toggle() {
    this.mode = this.other;
    localStorage.setItem(this.#storageKey, this.mode);
  }

  /** `items` must come newest first, as the library returns them. */
  apply<T extends { name: string }>(items: T[]): T[] {
    if (this.mode === "recent") return items;

    return [...items].sort((a, b) => collator.compare(a.name, b.name));
  }
}

function load(storageKey: string): SortMode | null {
  const saved = localStorage.getItem(storageKey);
  return saved === "recent" || saved === "name" ? saved : null;
}

export const albumSort = new SortStore("sort.albums", "recent");
export const artistSort = new SortStore("sort.artists", "name");
