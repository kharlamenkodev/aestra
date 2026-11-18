import { useCallback, useEffect, useState } from "react";
import { ApiError, listDirectory, type Listing } from "../api";

type Props = {
  onOpen: (path: string) => Promise<void>;
};

function describe(cause: unknown): string {
  return cause instanceof ApiError ? cause.detail : String(cause);
}

function folderIcon(stroke: string) {
  return (
    <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke={stroke} strokeWidth="2">
      <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
    </svg>
  );
}

export function DirectoryBrowser({ onOpen }: Props) {
  const [listing, setListing] = useState<Listing | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const browse = useCallback((path: string) => {
    setBusy(true);
    listDirectory(path)
      .then((next) => {
        setListing(next);
        setError(null);
      })
      .catch((cause: unknown) => {
        setError(describe(cause));
      })
      .finally(() => {
        setBusy(false);
      });
  }, []);

  useEffect(() => {
    browse("");
  }, [browse]);

  const listingPath = listing?.path ?? null;
  const parent = listing?.parent ?? null;
  const segments = (listingPath ?? "").split("/").filter((part) => part.length > 0);

  return (
    <div className="browser">
      <nav className="breadcrumb" data-testid="breadcrumb" aria-label="Path">
        {segments.length === 0 ? <span className="crumb mono">/</span> : (
          segments.map((segment, index) => (
            <button
              key={index}
              type="button"
              className="crumb mono"
              onClick={() => browse(`/${segments.slice(0, index + 1).join("/")}`)}
            >
              {segment}
            </button>
          ))
        )}
      </nav>
      {error === null ? null : <p className="browser-error">{error}</p>}
      <ul className="browser-entries">
        {parent === null ? null : (
          <li>
            <button
              type="button"
              className="browser-row"
              onClick={() => browse(parent)}
            >
              <svg
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="none"
                stroke="#989aa2"
                strokeWidth="2"
              >
                <path d="m12 5-6 6 6 6" />
              </svg>
              <span className="muted">..</span>
            </button>
          </li>
        )}
        {listing?.entries.map((entry) =>
          entry.is_dir
            ? (
              <li key={entry.name}>
                <button
                  type="button"
                  className="browser-row"
                  onClick={() => {
                    if (listingPath !== null) {
                      browse(`${listingPath}/${entry.name}`);
                    }
                  }}
                >
                  {folderIcon("#989aa2")}
                  <span>{entry.name}</span>
                </button>
              </li>
            )
            : (
              <li key={entry.name}>
                <div className="browser-row file" aria-disabled="true">
                  <svg
                    width="13"
                    height="13"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="#989aa2"
                    strokeWidth="2"
                  >
                    <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z" />
                    <path d="M14 2v6h6" />
                  </svg>
                  <span>{entry.name}</span>
                </div>
              </li>
            )
        )}
      </ul>
      <div className="browser-footer">
        <span className="muted hint">
          has <span className="mono">.sls/</span> store → reopens as known project
        </span>
        <button
          type="button"
          className="open-button"
          disabled={busy || listing === null}
          onClick={() => {
            if (listingPath !== null) {
              void onOpen(listingPath);
            }
          }}
        >
          {listingPath === null
            ? "Open"
            : `Open ${segments[segments.length - 1] ?? listingPath}`}
        </button>
      </div>
    </div>
  );
}
