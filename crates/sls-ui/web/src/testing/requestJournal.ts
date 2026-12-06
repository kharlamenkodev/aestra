type StoredPart = string | null | { absent: true };

/**
 * A bounded per-observation request log held in browser Storage under a unique
 * key: a genuine owned resource, created by the observing fixture with its key
 * generated inside the observation, appended per recorded request, and removed
 * on release. `undefined` parts are encoded with an object sentinel so they
 * survive JSON storage distinctly from `null`.
 */
export class RequestJournal {
  constructor(
    private readonly storage: Storage,
    private readonly key: string,
  ) {}

  record(parts: readonly (string | null | undefined)[]): void {
    const encoded: StoredPart[] = parts.map((part) => part === undefined ? { absent: true } : part);
    this.storage.setItem(this.key, JSON.stringify([...this.stored(), encoded]));
  }

  entries(): (string | null | undefined)[][] {
    return this.stored().map((encoded) =>
      encoded.map((part) => (typeof part === "object" && part !== null ? undefined : part))
    );
  }

  release(): void {
    this.storage.removeItem(this.key);
  }

  private stored(): StoredPart[][] {
    const raw = this.storage.getItem(this.key);
    return raw === null ? [] : (JSON.parse(raw) as StoredPart[][]);
  }
}
