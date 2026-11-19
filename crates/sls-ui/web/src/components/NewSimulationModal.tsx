import { useState } from "react";
import { ApiError } from "../api";
import { MOVE_AWAY, PERPENDICULAR_CROSSING, type Preset, submitPreset } from "../presets";

function describe(cause: unknown): string {
  return cause instanceof ApiError ? cause.detail : String(cause);
}

const CARDS: { preset: Preset; trajectory: string }[] = [
  {
    preset: MOVE_AWAY,
    trajectory: "UE [100,0,1.5] → [200,0,1.5] · 10 m/s",
  },
  {
    preset: PERPENDICULAR_CROSSING,
    trajectory: "UE [100,−150,1.5] → [100,+150,1.5] · 10 m/s",
  },
];

function PresetCard(
  { preset, trajectory, submitting, onStart }: {
    preset: Preset;
    trajectory: string;
    submitting: boolean;
    onStart: (preset: Preset) => void;
  },
) {
  return (
    <div className="pcard">
      <div className="preset-tags">
        {preset.tags.map((tag) => <span key={tag} className="tag">{tag}</span>)}
      </div>
      <div className="preset-name">{preset.label}</div>
      <p className="preset-desc muted">{preset.description}</p>
      <div className="preset-path muted mono">{trajectory}</div>
      <button
        type="button"
        className="start"
        disabled={submitting}
        onClick={() => onStart(preset)}
      >
        Start simulation
      </button>
    </div>
  );
}

export function NewSimulationModal(
  { projectId, onClose }: { projectId: string; onClose: () => void },
) {
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const start = async (preset: Preset) => {
    setSubmitting(true);
    setError(null);
    try {
      await submitPreset(projectId, preset);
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
          {CARDS.map(({ preset, trajectory }) => (
            <PresetCard
              key={preset.id}
              preset={preset}
              trajectory={trajectory}
              submitting={submitting}
              onStart={(selected) => void start(selected)}
            />
          ))}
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
