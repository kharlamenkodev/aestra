export function App() {
  return (
    <div className="shell">
      <aside className="sidebar">
        <header className="brand">
          <span className="mark">S</span>
          <span className="title">SLS UI</span>
          <span className="version">v0.1</span>
        </header>
        {/* project switcher, New Simulation, filters, and the simulation list land in later tickets */}
      </aside>
      <main className="content">
        <section className="empty-state">
          <h1>Open project</h1>
          <p>Pick a folder on this machine to see its simulations.</p>
        </section>
      </main>
    </div>
  );
}
