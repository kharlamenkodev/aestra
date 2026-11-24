import type { JobError } from "../api";

export function ErrorCard({ error }: { error: JobError }) {
  const context = error.context;
  return (
    <section className="card error-card">
      <div className="error-label">ERROR</div>
      <div className="mono error-code">{error.code}</div>
      <p className="error-message">{error.message}</p>
      {context === undefined ? null : (
        <dl className="error-context">
          {context.scenario_id === undefined ? null : (
            <>
              <dt>Scenario</dt>
              <dd>{context.scenario_id}</dd>
            </>
          )}
          {context.tick === undefined ? null : (
            <>
              <dt>Tick</dt>
              <dd>{context.tick}</dd>
            </>
          )}
          {context.t_s === undefined ? null : (
            <>
              <dt>Time (s)</dt>
              <dd>{context.t_s}</dd>
            </>
          )}
          {context.ue_id === undefined ? null : (
            <>
              <dt>UE</dt>
              <dd>{context.ue_id}</dd>
            </>
          )}
          {context.node_id === undefined ? null : (
            <>
              <dt>Node</dt>
              <dd>{context.node_id}</dd>
            </>
          )}
          {context.parameter === undefined ? null : (
            <>
              <dt>Parameter</dt>
              <dd className="mono">{context.parameter}</dd>
            </>
          )}
          {context.observed === undefined ? null : (
            <>
              <dt>Observed</dt>
              <dd>{context.observed}</dd>
            </>
          )}
          {context.expected === undefined ? null : (
            <>
              <dt>Expected</dt>
              <dd>{context.expected}</dd>
            </>
          )}
        </dl>
      )}
      {error.cause === undefined ? null : <p className="error-cause">{error.cause.message}</p>}
    </section>
  );
}
