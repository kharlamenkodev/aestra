import { useState } from "react";
import { ApiError } from "../api";
import { MOVE_AWAY, submitPreset } from "../presets";

function describe(cause: unknown): string {
  return cause instanceof ApiError ? cause.detail : String(cause);
}

export function NewSimulationModal(
  { projectId, onClose }: { projectId: string; onClose: () => void },
) {
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const start = async () => {
    setSubmitting(true);
    setError(null);
    try {
      await submitPreset(projectId, MOVE_AWAY);
      onClose();
    } catch (cause: unknown) {
      setError(describe(cause));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="picker-backdrop">
      <div className="picker modal-frame">
        <div className="picker-head">
          <div>
            <div className="picker-title">New Simulation</div>
            <p className="picker-subtitle muted">
              Predefined scenarios — parameters are fixed. Custom scenarios arrive in a later
              release.
            </p>
          </div>
          <button type="button" className="picker-close" onClick={onClose}>✕</button>
        </div>
        <div className="preset-grid">
          <div className="pcard">
            <div className="preset-tags">
              {MOVE_AWAY.tags.map((tag) => <span key={tag} className="tag">{tag}</span>)}
            </div>
            <div className="preset-name">{MOVE_AWAY.label}</div>
            <p className="preset-desc muted">{MOVE_AWAY.description}</p>
            <div className="preset-path muted mono">UE [100,0,1.5] → [200,0,1.5] · 10 m/s</div>
            <button
              type="button"
              className="start"
              disabled={submitting}
              onClick={() => void start()}
            >
              Start simulation
            </button>
          </div>
        </div>
        {error === null ? null : <p className="preset-error">{error}</p>}
        <p className="preset-foot muted">
          Both presets run on the shared local server at{" "}
          <span className="mono">localhost:8935</span>{" "}
          — closing the tab never stops a running simulation.
        </p>
      </div>
    </div>
  );
}
