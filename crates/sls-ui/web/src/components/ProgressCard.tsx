import type { JobDetail } from "../api";

function grouped(value: number): string {
  return String(value).replace(/\B(?=(\d{3})+(?!\d))/g, " ");
}

function remainingSeconds(detail: JobDetail, now: number): number | null {
  const startedAt = detail.started_at;
  if (startedAt === undefined) {
    return null;
  }
  const elapsed = (now - Date.parse(startedAt)) / 1000;
  const completed = detail.progress.completed_points;
  const total = detail.progress.total_points;
  if (elapsed <= 0 || completed <= 0 || total <= completed) {
    return null;
  }
  return (total - completed) / (completed / elapsed);
}

// Terminal jobs keep their counts as an audit record; the bar takes the job's
// state color so a failed or cancelled run no longer reads as "running". Only
// active jobs get the remaining-time hint (see remainingSeconds).
export function ProgressCard({ detail, color }: { detail: JobDetail; color: string }) {
  const progress = detail.progress;
  const percent = progress.total_points === 0
    ? 0
    : Math.min(100, Math.max(0, progress.completed_points / progress.total_points * 100));
  const active = detail.state === "queued" || detail.state === "running";
  const left = active ? remainingSeconds(detail, Date.now()) : null;
  return (
    <section className="card progress-card">
      <div className="progress-head">
        <span className="progress-label">PROGRESS</span>
        <span className="mono progress-counts">
          {grouped(progress.completed_points)}{" "}
          <span className="muted">/ {grouped(progress.total_points)} ticks</span>
        </span>
        <span className="muted mono progress-hint">
          {Math.round(percent)}%
          {left === null ? "" : ` · ~${left.toFixed(1)} s left`}
        </span>
      </div>
      <div className="progress-track">
        <i style={{ width: `${percent}%`, background: color }} />
      </div>
    </section>
  );
}
