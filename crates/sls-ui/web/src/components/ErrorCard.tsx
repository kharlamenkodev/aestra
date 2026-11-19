import type { JobError } from "../api";

export function ErrorCard({ error }: { error: JobError }) {
  return (
    <section className="card error-card">
      <div className="error-label">ERROR</div>
      <div className="mono error-code">{error.code}</div>
      <p className="error-message">{error.message}</p>
    </section>
  );
}
