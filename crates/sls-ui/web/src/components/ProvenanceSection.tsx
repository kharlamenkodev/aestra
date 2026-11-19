export function ProvenanceSection({ provenance }: { provenance: unknown }) {
  return (
    <details className="card dash-details">
      <summary className="dash-summary">
        Provenance
        <span className="muted dash-summary-note">model revisions · references</span>
        <span className="muted dash-summary-caret">▸</span>
      </summary>
      <pre className="mono dash-pre">{JSON.stringify(provenance, null, 2)}</pre>
    </details>
  );
}
