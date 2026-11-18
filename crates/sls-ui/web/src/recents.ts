export type Recent = { root: string; name: string };

const STORAGE_KEY = "sls-ui.recents";
const RECENTS_CAP = 10;

function persisted(recents: Recent[]): void {
  window.localStorage.setItem(STORAGE_KEY, JSON.stringify(recents));
}

export function loadRecents(): Recent[] {
  const raw = window.localStorage.getItem(STORAGE_KEY);
  if (raw === null) {
    return [];
  }
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed.filter(
      (item): item is Recent =>
        typeof item === "object"
        && item !== null
        && typeof (item as Recent).root === "string"
        && typeof (item as Recent).name === "string",
    );
  } catch {
    return [];
  }
}

export function remember(recent: Recent): void {
  const next = [
    recent,
    ...loadRecents().filter((existing) => existing.root !== recent.root),
  ];
  persisted(next.slice(0, RECENTS_CAP));
}

export function forget(root: string): void {
  persisted(loadRecents().filter((existing) => existing.root !== root));
}
