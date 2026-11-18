import { loadRecents, type Recent } from "../recents";

type Props = {
  onPick: (recent: Recent) => void;
};

export function Recents({ onPick }: Props) {
  const recents = loadRecents();
  return (
    <nav className="recents" aria-label="Recent projects">
      <div className="recents-label">RECENT</div>
      {recents.length === 0
        ? <p className="muted recents-empty">No recent projects</p>
        : (
          <ul className="recents-list">
            {recents.map((recent) => (
              <li key={recent.root}>
                <button
                  type="button"
                  className="browser-row recent-row"
                  onClick={() => onPick(recent)}
                >
                  <svg
                    width="13"
                    height="13"
                    viewBox="0 0 24 24"
                    fill="none"
                    stroke="#989aa2"
                    strokeWidth="2"
                  >
                    <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
                  </svg>
                  <span className="recent-name">{recent.name}</span>
                  <span className="muted mono recent-root">{recent.root}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
    </nav>
  );
}
