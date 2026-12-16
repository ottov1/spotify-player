// Light/dark theme. Light by default; the choice persists across launches.

export type Theme = "light" | "dark";

const STORAGE_KEY = "theme";
const DEFAULT_THEME: Theme = "light";

class ThemeStore {
  current = $state<Theme>(load());

  constructor() {
    apply(this.current);
  }

  toggle() {
    this.current = this.current === "light" ? "dark" : "light";
    localStorage.setItem(STORAGE_KEY, this.current);
    apply(this.current);
  }
}

function load(): Theme {
  const saved = localStorage.getItem(STORAGE_KEY);
  return saved === "dark" || saved === "light" ? saved : DEFAULT_THEME;
}

function apply(theme: Theme) {
  document.documentElement.dataset.theme = theme;
}

export const theme = new ThemeStore();
