type Props = {
  shuttingDown: boolean;
  error: string | null;
  onShutdown: () => void;
};

export function SettingsSection({ shuttingDown, error, onShutdown }: Props) {
  return (
    <section className="settings-section">
      <h2 className="settings-title">Settings</h2>
      <button
        type="button"
        className="btn dang"
        disabled={shuttingDown}
        onClick={onShutdown}
      >
        Shutdown
      </button>
      {error === null ? null : <p className="settings-error">{error}</p>}
    </section>
  );
}
