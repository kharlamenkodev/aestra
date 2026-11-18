import type { Recent } from "../recents";
import { DirectoryBrowser } from "./DirectoryBrowser";
import { Recents } from "./Recents";

type Props = {
  error: string | null;
  onOpen: (root: string) => Promise<void>;
  onPickRecent: (recent: Recent) => void;
  onClose: () => void;
};

export function ProjectPicker({ error, onOpen, onPickRecent, onClose }: Props) {
  return (
    <div className="picker-backdrop" role="dialog" aria-label="Open project">
      <div className="picker">
        <div className="picker-head">
          <div>
            <div className="picker-title">Open project</div>
            <p className="picker-subtitle muted">
              Projects live on this machine — the server lists its own directories.
            </p>
          </div>
          <button type="button" className="picker-close muted" onClick={onClose}>
            ✕
          </button>
        </div>
        {error === null ? null : <p className="picker-error">{error}</p>}
        <div className="picker-body">
          <Recents onPick={onPickRecent} />
          <div className="picker-browser">
            <DirectoryBrowser onOpen={onOpen} />
          </div>
        </div>
      </div>
    </div>
  );
}
