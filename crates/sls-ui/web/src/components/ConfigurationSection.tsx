import type { ResolvedConfiguration } from "../api";

export function ConfigurationSection(
  { configuration }: { configuration: ResolvedConfiguration },
) {
  return (
    <details className="card dash-details" open>
      <summary className="dash-summary">
        Resolved configuration
        <span className="muted dash-summary-note">frozen at admission</span>
        <span className="muted dash-summary-caret">▾</span>
      </summary>
      <pre className="mono dash-pre">{JSON.stringify(configuration, null, 2)}</pre>
    </details>
  );
}
