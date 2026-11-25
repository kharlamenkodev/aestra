import { useEffect, useState } from "react";
import { ApiError, launchScenario, listScenarios, type Scenario } from "../api";
import { ScenarioPreview } from "./ScenarioPreview";

function describe(cause: unknown): string {
  return cause instanceof ApiError ? cause.detail : String(cause);
}

function grouped(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
}

function ueLabel(count: number): string {
  return `${grouped(count)} UE${count === 1 ? "" : "s"}`;
}

function ScenarioCard(
  { scenario, submitting, onStart }: {
    scenario: Scenario;
    submitting: boolean;
    onStart: (scenario: Scenario) => void;
  },
) {
  return (
    <div className="pcard">
      <ScenarioPreview label={scenario.label} preview={scenario.preview} />
      <div className="preset-tags">
        {scenario.tags.map((tag) => <span key={tag} className="tag">{tag}</span>)}
        <span className="tag">{grouped(scenario.tick_count)} ticks</span>
        <span className="tag">{ueLabel(scenario.ue_count)}</span>
      </div>
      <div className="preset-name">{scenario.label}</div>
      <p className="preset-desc muted">{scenario.description}</p>
      <div className="preset-path muted mono">{scenario.trajectory}</div>
      <div className="legend">
        <span>
          <span className="dot" style={{ background: "#22c55e" }} />
          gNodeB
        </span>
        <span>
          <span className="dot" style={{ background: "#c6c8ce" }} />
          UE
        </span>
      </div>
      <button
        type="button"
        className="start"
        disabled={submitting}
        onClick={() => onStart(scenario)}
      >
        Start simulation
      </button>
    </div>
  );
}

export function NewSimulationModal(
  { projectId, onClose }: { projectId: string; onClose: () => void },
) {
  const [scenarios, setScenarios] = useState<Scenario[] | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    listScenarios()
      .then((catalog) => {
        if (alive) {
          setScenarios(catalog);
        }
      })
      .catch((cause: unknown) => {
        if (alive) {
          setLoadError(describe(cause));
        }
      });
    return () => {
      alive = false;
    };
  }, []);

  const start = async (scenario: Scenario) => {
    setSubmitting(true);
    setError(null);
    try {
      await launchScenario(projectId, scenario.id);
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
              Scenarios served by the local server — parameters are fixed.
            </p>
          </div>
          <button type="button" className="picker-close" onClick={onClose}>✕</button>
        </div>
        {scenarios === null
          ? (
            loadError === null
              ? <p className="muted">Loading scenarios…</p>
              : <p className="preset-error">{loadError}</p>
          )
          : (
            <div className="preset-grid">
              {scenarios.map((scenario) => (
                <ScenarioCard
                  key={scenario.id}
                  scenario={scenario}
                  submitting={submitting}
                  onStart={(selected) => void start(selected)}
                />
              ))}
            </div>
          )}
        {error === null ? null : <p className="preset-error">{error}</p>}
        <p className="preset-foot muted">
          Scenarios run on the shared local server at <span className="mono">localhost:8935</span>
          {" "}
          — closing the tab never stops a running simulation.
        </p>
      </div>
    </div>
  );
}
