import { useEffect, useRef, useState } from "react";
import { cancelJob, type JobDetail, jobDetail, type JobState, type JobSummary } from "../api";
import { copyText } from "../clipboard";
import { describeCause, shortId } from "../connection";
import { deriveLabel, deriveName } from "../names";
import { readPresets } from "../presets";
import { ConfigurationSection } from "./ConfigurationSection";
import { ErrorCard } from "./ErrorCard";
import { MetaGrid } from "./MetaGrid";
import { ProgressCard } from "./ProgressCard";
import { ProvenanceSection } from "./ProvenanceSection";

const STATE_COLORS: Record<JobState, string> = {
  queued: "#d4a72c",
  running: "#60a5fa",
  succeeded: "#4ade80",
  failed: "#f87171",
  cancelled: "#989aa2",
};

function grouped(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
}

function summaryOf(detail: JobDetail): JobSummary {
  return {
    id: detail.id,
    state: detail.state,
    admission_sequence: detail.admission_sequence,
    created_at: detail.created_at,
    started_at: detail.started_at,
    finished_at: detail.finished_at,
    progress: detail.progress,
  };
}

function subtitleFor(detail: JobDetail, label: string): string {
  const parts = [`Preset: ${label}`];
  if (detail.configuration.kind !== undefined) {
    parts.push(`workload ${detail.configuration.kind}`);
  }
  const spacing = detail.configuration.radio?.subcarrier_spacing_hz;
  if (typeof spacing === "number" && Number.isFinite(spacing)) {
    parts.push(`${grouped(spacing / 1000)} kHz SCS`);
  }
  return parts.join(" · ");
}

export function Dashboard(
  { projectId, jobId, projectRoot, onFetchFailure }: {
    projectId: string;
    jobId: string;
    projectRoot: string;
    onFetchFailure?: (cause: unknown) => void;
  },
) {
  const [detail, setDetail] = useState<JobDetail | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [copyError, setCopyError] = useState<string | null>(null);
  const [cancelling, setCancelling] = useState(false);
  const [cancelError, setCancelError] = useState<string | null>(null);
  const copyTimer = useRef<number | null>(null);

  useEffect(() => {
    let alive = true;
    let inFlight = false;
    const refresh = async () => {
      // A slow fetch must not be raced by the next polling tick: overlapping
      // refreshes would starve the state update whenever latency exceeds the
      // interval, leaving the dashboard permanently blank.
      if (inFlight) {
        return;
      }
      inFlight = true;
      try {
        const snapshot = await jobDetail(projectId, jobId);
        if (alive) {
          setDetail(snapshot);
          setLoadError(null);
        }
      } catch (cause: unknown) {
        if (alive) {
          setLoadError(describeCause(cause));
          onFetchFailure?.(cause);
        }
      } finally {
        inFlight = false;
      }
    };
    void refresh();
    const timer = setInterval(() => void refresh(), 1000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [projectId, jobId, onFetchFailure]);

  useEffect(() => () => {
    if (copyTimer.current !== null) {
      window.clearTimeout(copyTimer.current);
    }
  }, []);

  if (loadError !== null) {
    return <p className="dash-error">{loadError}</p>;
  }
  if (detail === null) {
    return null;
  }

  const color = STATE_COLORS[detail.state];
  const summary = summaryOf(detail);
  const label = deriveLabel(summary, readPresets());
  const name = deriveName(summary, readPresets());
  const active = detail.state === "queued" || detail.state === "running";

  const copy = async () => {
    try {
      await copyText(detail.id);
      setCopied(true);
      setCopyError(null);
      if (copyTimer.current !== null) {
        window.clearTimeout(copyTimer.current);
      }
      copyTimer.current = window.setTimeout(() => setCopied(false), 2000);
    } catch (cause: unknown) {
      setCopyError(describeCause(cause));
    }
  };

  const cancel = async () => {
    setCancelling(true);
    try {
      await cancelJob(projectId, jobId);
      setCancelError(null);
    } catch (cause: unknown) {
      setCancelError(describeCause(cause));
    } finally {
      setCancelling(false);
    }
  };

  return (
    <div className="dash">
      <header className="dash-head">
        <div className="dash-title-row">
          <h1 className="dash-title">{name}</h1>
          <span
            className="dash-badge"
            style={{
              color,
              background: `${color}1c`,
              borderColor: `${color}44`,
            }}
          >
            {detail.state.toUpperCase()}
          </span>
          <div className="dash-actions">
            <button type="button" className="btn dash-copy" onClick={() => void copy()}>
              {copied ? "Copied" : `${shortId(detail.id)} ⧉ Copy Job ID`}
            </button>
            {active
              ? (
                <button
                  type="button"
                  className="btn dang"
                  disabled={cancelling}
                  onClick={() => void cancel()}
                >
                  ■ Cancel
                </button>
              )
              : null}
          </div>
        </div>
        <p className="dash-subtitle">{subtitleFor(detail, label)}</p>
        {copyError === null ? null : <p className="dash-error">{copyError}</p>}
        {cancelError === null ? null : <p className="dash-error">{cancelError}</p>}
      </header>
      <div className="dash-body">
        <MetaGrid detail={detail} projectRoot={projectRoot} />
        <ProgressCard detail={detail} color={color} />
        {detail.error === undefined ? null : <ErrorCard error={detail.error} />}
        <ConfigurationSection configuration={detail.configuration} />
        <ProvenanceSection provenance={detail.provenance} />
      </div>
    </div>
  );
}
