import { render } from "@testing-library/react";
import type { ReactElement } from "react";

export type FetchAnswer = (url: string, init: RequestInit | undefined) => Promise<Response>;

/**
 * Owns one rendered UI tree and the global fetch binding it runs against.
 * `mount` acquires the binding, a private container, and the render; `release`
 * restores the exact prior fetch binding and removes the tree, and is safe to
 * call after a partial acquisition or more than once.
 */
export class MountedUi {
  private acquired = false;
  private priorFetch: typeof globalThis.fetch | undefined;
  private container: HTMLElement | undefined;
  private view: { unmount: () => void } | undefined;

  constructor(
    private readonly element: ReactElement,
    private readonly answer: FetchAnswer,
  ) {}

  mount(): HTMLElement {
    if (this.acquired) {
      throw new Error("this MountedUi is already mounted");
    }
    try {
      this.priorFetch = globalThis.fetch;
      this.acquired = true;
      this.container = document.createElement("div");
      globalThis.fetch = (input: RequestInfo | URL, init?: RequestInit) =>
        this.answer(String(input), init);
      document.body.appendChild(this.container);
      this.view = render(this.element, { container: this.container });
      return this.container;
    } catch (setup) {
      try {
        this.release();
      } catch (cleanup) {
        throw new AggregateError(
          [setup, cleanup],
          "mounting the UI failed and releasing the partial acquisition also failed",
        );
      }
      throw setup;
    }
  }

  release(): void {
    if (!this.acquired) {
      return;
    }
    this.acquired = false;
    try {
      try {
        this.view?.unmount();
      } finally {
        this.view = undefined;
        this.container?.remove();
        this.container = undefined;
      }
    } finally {
      globalThis.fetch = this.priorFetch as typeof globalThis.fetch;
      this.priorFetch = undefined;
    }
  }
}

const RECENTS_KEY = "sls-ui.recents";

/**
 * Owns the recents localStorage key for one observation: `occupy` installs the
 * bound initial value (or removes the key), `release` restores the exact prior
 * value. Safe to release after a partial occupation or more than once.
 */
export class RecentsRecord {
  private prior: string | null | undefined;

  constructor(private readonly initial: readonly unknown[] | null) {}

  occupy(): void {
    this.prior = window.localStorage.getItem(RECENTS_KEY);
    if (this.initial === null) {
      window.localStorage.removeItem(RECENTS_KEY);
    } else {
      window.localStorage.setItem(RECENTS_KEY, JSON.stringify(this.initial));
    }
  }

  release(): void {
    if (this.prior === undefined) {
      return;
    }
    if (this.prior === null) {
      window.localStorage.removeItem(RECENTS_KEY);
    } else {
      window.localStorage.setItem(RECENTS_KEY, this.prior);
    }
    this.prior = undefined;
  }
}
