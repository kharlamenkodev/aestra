import type { Project } from "../api";

type Props = {
  project: Project | null;
  onOpenPicker: () => void;
};

export function ProjectSwitcher({ project, onOpenPicker }: Props) {
  return (
    <button type="button" className="switcher" onClick={onOpenPicker}>
      <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="#4ade80" strokeWidth="2">
        <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
      </svg>
      <span className="switcher-text">
        <span className="switcher-name">{project?.name ?? "Open project"}</span>
        {project === null ? null : <span className="switcher-root muted mono">{project.root}</span>}
      </span>
    </button>
  );
}
