import { useEffect, useState } from "react";
import { ApiError, cancelJob, type JobState, type JobSummary, listAllJobs } from "../api";
import { deriveLabel, formatShort } from "../names";

const PRESETS_KEY = "sls-ui.presets";

const STATE_COLORS: Record<JobState, string> = {
  queued: "#d4a72c",
  running: "#60a5fa",
  succeeded: "#4ade80",
  failed: "#f87171",
  cancelled: "#989aa2",
};

type Filter = "all" | JobState;

const FILTERS: { key: Filter; label: string }[] = [
  { key: "all", label: "All" },
  { key: "queued", label: "Queued" },
  { key: "running", label: "Running" },
  { key: "succeeded", label: "Succeeded" },
  { key: "failed", label: "Failed" },
  { key: "cancelled", label: "Cancelled" },
];

function readPresets(): Map<string, string> {
  const raw = window.localStorage.getItem(PRESETS_KEY);
  if (raw === null) {
    return new Map();
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return new Map();
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    return new Map();
  }
  const presets = new Map<string, string>();
  for (const [id, label] of Object.entries(parsed)) {
    if (typeof label === "string") {
      presets.set(id, label);
    }
  }
  return presets;
}

function progressPercent(job: JobSummary): number | null {
  const progress = job.progress;
  if (progress === undefined || progress.total_points === 0) {
    return null;
  }
  return Math.min(100, Math.max(0, progress.completed_points / progress.total_points * 100));
}

function grouped(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
}

function describe(cause: unknown): string {
  return cause instanceof ApiError ? cause.detail : String(cause);
}

export function SimulationList({ projectId }: { projectId: string }) {
  const [jobs, setJobs] = useState<JobSummary[]>([]);
  const [filter, setFilter] = useState<Filter>("all");
  const [error, setError] = useState<string | null>(null);
  const [presets, setPresets] = useState(readPresets);
  const [cancelling, setCancelling] = useState<Set<string>>(new Set());
  const [rowErrors, setRowErrors] = useState<Map<string, string>>(new Map());

  const cancel = async (job: JobSummary) => {
    setCancelling((prev) => new Set(prev).add(job.id));
    try {
      await cancelJob(projectId, job.id);
      setRowErrors((prev) => {
        const next = new Map(prev);
        next.delete(job.id);
        return next;
      });
    } catch (cause: unknown) {
      setRowErrors((prev) => new Map(prev).set(job.id, describe(cause)));
    } finally {
      setCancelling((prev) => {
        const next = new Set(prev);
        next.delete(job.id);
        return next;
      });
    }
  };

  useEffect(() => {
    let alive = true;
    let latest = 0;
    setJobs([]);
    setError(null);
    const refresh = async () => {
      const ticket = ++latest;
      try {
        const all = await listAllJobs(projectId);
        if (!alive || ticket !== latest) {
          return;
        }
        setJobs(all);
        setPresets(readPresets());
        setError(null);
      } catch (cause: unknown) {
        if (!alive || ticket !== latest) {
          return;
        }
        setError(describe(cause));
      }
    };
    void refresh();
    const timer = setInterval(() => void refresh(), 1000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [projectId]);

  const counts = new Map<Filter, number>();
  for (const option of FILTERS) {
    counts.set(
      option.key,
      option.key === "all" ? jobs.length : jobs.filter((job) => job.state === option.key).length,
    );
  }
  const visible = filter === "all" ? jobs : jobs.filter((job) => job.state === filter);

  return (
    <div className="sim-panel">
      <div className="chips">
        {FILTERS.map((option) => (
          <button
            key={option.key}
            type="button"
            className={filter === option.key ? "chip on" : "chip"}
            onClick={() => setFilter(option.key)}
          >
            {option.label} {counts.get(option.key)}
          </button>
        ))}
      </div>
      {error === null ? null : <p className="sim-error">{error}</p>}
      <div className="sim-list">
        {visible.map((job) => {
          const percent = progressPercent(job);
          const active = job.state === "queued" || job.state === "running";
          const color = STATE_COLORS[job.state];
          const progress = job.progress;
          const withBar = active && percent !== null && progress !== undefined;
          return (
            <div className="sim-row" key={job.id}>
              <div className="sim-head">
                <span
                  className="dot"
                  style={job.state === "running"
                    ? { background: color, boxShadow: `0 0 6px ${color}88` }
                    : { background: color }}
                />
                <span className="sim-name">{deriveLabel(job, presets)}</span>
                {withBar ? null : <span className="sim-state">{job.state}</span>}
              </div>
              <div className="sim-meta">{`timeline · ${formatShort(job.created_at)}`}</div>
              {withBar
                ? (
                  <>
                    <div className="bar">
                      <i style={{ width: `${percent}%`, background: color }} />
                    </div>
                    <div className="sim-meta mono">
                      {grouped(progress.completed_points)} / {grouped(progress.total_points)}{" "}
                      ticks · {job.state}
                    </div>
                  </>
                )
                : null}
              {active
                ? (
                  <button
                    type="button"
                    className="btn dang row-cancel"
                    disabled={cancelling.has(job.id)}
                    onClick={() => void cancel(job)}
                  >
                    ■ Cancel
                  </button>
                )
                : null}
              {rowErrors.has(job.id) ? <p className="sim-error">{rowErrors.get(job.id)}</p> : null}
            </div>
          );
        })}
      </div>
    </div>
  );
}
