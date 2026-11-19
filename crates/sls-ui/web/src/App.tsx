import { useCallback, useEffect, useRef, useState } from "react";
import {
  ApiError,
  health,
  openProject,
  type Project,
  type ServerInfo,
  serverInfo,
  shutdownServer,
} from "./api";
import { Dashboard } from "./components/Dashboard";
import { NewSimulationModal } from "./components/NewSimulationModal";
import { ProjectPicker } from "./components/ProjectPicker";
import { ProjectSwitcher } from "./components/ProjectSwitcher";
import { ServerFooter } from "./components/ServerFooter";
import { SettingsSection } from "./components/SettingsSection";
import { SimulationList } from "./components/SimulationList";
import {
  type Connection,
  describeCause,
  describeRefusal,
  nextConnectionOnFailure,
  nextConnectionOnRetrySuccess,
} from "./connection";
import { forget, loadRecents, type Recent, remember } from "./recents";

function isMissingProjectRoot(cause: unknown): boolean {
  return (
    cause instanceof ApiError
    && cause.status === 422
    && cause.code === "invalid_project_root"
  );
}

export function App() {
  const [project, setProject] = useState<Project | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);
  const [modalOpen, setModalOpen] = useState(false);
  const [selectedJobId, setSelectedJobId] = useState<string | null>(null);
  const [connection, setConnection] = useState<Connection>("ok");
  const [lifecycleError, setLifecycleError] = useState<string | null>(null);
  const [server, setServer] = useState<ServerInfo | null>(null);
  const [shuttingDown, setShuttingDown] = useState(false);
  const reopened = useRef(false);

  const reportFetchFailure = useCallback((cause: unknown) => {
    setConnection((prev) => nextConnectionOnFailure(prev, cause));
  }, []);

  useEffect(() => {
    let alive = true;
    serverInfo()
      .then((info) => {
        if (alive) {
          setServer(info);
        }
      })
      .catch((cause: unknown) => {
        if (!alive) {
          return;
        }
        if (cause instanceof ApiError) {
          setLifecycleError(describeRefusal(cause));
        }
        setConnection((prev) => nextConnectionOnFailure(prev, cause));
      });
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    if (connection === "stopped") {
      return;
    }
    let alive = true;
    const probe = async () => {
      try {
        await health();
      } catch (cause: unknown) {
        if (alive) {
          setConnection((prev) => nextConnectionOnFailure(prev, cause));
        }
      }
    };
    void probe();
    const timer = setInterval(() => void probe(), 1000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, [connection]);

  const retry = useCallback(async () => {
    try {
      await health();
      setConnection((prev) => nextConnectionOnRetrySuccess(prev));
      try {
        setServer(await serverInfo());
      } catch {
        // Server identity is best-effort once the banner is cleared.
      }
    } catch (cause: unknown) {
      setConnection((prev) => nextConnectionOnFailure(prev, cause));
    }
  }, []);

  const shutdown = useCallback(async () => {
    setShuttingDown(true);
    try {
      await shutdownServer();
    } catch (cause: unknown) {
      setLifecycleError(describeRefusal(cause));
      setShuttingDown(false);
      return;
    }
    setLifecycleError(null);
    try {
      await health();
    } catch {
      // The listener is draining; the stopped state renders regardless.
    }
    setConnection("stopped");
    setShuttingDown(false);
  }, []);

  const open = useCallback(async (root: string, dropMissingRecent = false) => {
    try {
      const opened = await openProject(root);
      setProject(opened);
      setSelectedJobId(null);
      remember({ root: opened.root, name: opened.name });
      setOpenError(null);
      setPickerOpen(false);
    } catch (cause) {
      if (dropMissingRecent && isMissingProjectRoot(cause)) {
        forget(root);
      }
      setOpenError(describeCause(cause));
      setPickerOpen(true);
    }
  }, []);

  useEffect(() => {
    if (reopened.current) {
      return;
    }
    reopened.current = true;
    const recents = loadRecents();
    const latest: Recent | undefined = recents[0];
    if (latest === undefined) {
      setPickerOpen(true);
      return;
    }
    void open(latest.root, true);
  }, [open]);

  const pickRecent = useCallback(
    (recent: Recent) => {
      void open(recent.root);
    },
    [open],
  );

  if (connection === "stopped") {
    return (
      <div className="shell">
        <main className="content">
          <section className="empty-state stopped-state">
            <h1>SLS UI server stopped</h1>
            <p>
              {"start it again with "}
              <code>sls ui</code>
            </p>
          </section>
        </main>
      </div>
    );
  }

  return (
    <div className="shell">
      <aside className="sidebar">
        <header className="brand">
          <span className="mark">S</span>
          <span className="title">SLS UI</span>
          <span className="version">v0.1</span>
        </header>
        <ProjectSwitcher project={project} onOpenPicker={() => setPickerOpen(true)} />
        {project === null
          ? null
          : (
            <SimulationList
              projectId={project.id}
              onSelect={setSelectedJobId}
              onFetchFailure={reportFetchFailure}
            />
          )}
        <button
          type="button"
          className="new-simulation"
          disabled={project === null}
          onClick={() => setModalOpen(true)}
        >
          + New Simulation
        </button>
        <div className="sidebar-foot">
          <SettingsSection
            shuttingDown={shuttingDown}
            error={lifecycleError}
            onShutdown={() => void shutdown()}
          />
          <ServerFooter server={server} />
        </div>
      </aside>
      <main className="content">
        {connection === "down"
          ? (
            <div className="conn-banner" role="alert">
              <span>Cannot reach the local server</span>
              <button type="button" className="btn" onClick={() => void retry()}>
                Retry
              </button>
            </div>
          )
          : null}
        {project === null
          ? (
            <section className="empty-state">
              <h1>Open project</h1>
              <p>Pick a folder on this machine to see its simulations.</p>
            </section>
          )
          : selectedJobId === null
          ? (
            <section className="empty-state">
              <h1>No simulations yet</h1>
              <p>{project.name} has no simulations.</p>
            </section>
          )
          : (
            <Dashboard
              key={selectedJobId}
              projectId={project.id}
              jobId={selectedJobId}
              projectRoot={project.root}
              onFetchFailure={reportFetchFailure}
            />
          )}
      </main>
      {pickerOpen
        ? (
          <ProjectPicker
            error={openError}
            onOpen={open}
            onPickRecent={pickRecent}
            onClose={() => setPickerOpen(false)}
          />
        )
        : null}
      {modalOpen && project !== null
        ? <NewSimulationModal projectId={project.id} onClose={() => setModalOpen(false)} />
        : null}
    </div>
  );
}
