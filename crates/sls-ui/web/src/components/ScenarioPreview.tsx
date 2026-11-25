import { useEffect, useMemo, useState } from "react";
import type { ScenarioPreview as ScenarioPreviewData } from "../api";
import { type PreviewPoint, projectPreview } from "./projectPreview";

const VIEWPORT = { width: 220, height: 120, padding: 16 };
const LOOP_MS = 3_200;

function prefersReducedMotion(): boolean {
  return typeof window.matchMedia === "function"
    && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function polyline(points: PreviewPoint[]): string {
  return points.map((point) => `${point.x},${point.y}`).join(" ");
}

export function ScenarioPreview(
  { label, preview }: { label: string; preview: ScenarioPreviewData },
) {
  const projected = useMemo(() => projectPreview(preview, VIEWPORT), [preview]);
  const [frame, setFrame] = useState(0);
  useEffect(() => {
    if (projected.frames.length < 2) {
      return;
    }
    if (prefersReducedMotion()) {
      setFrame(projected.frames.length - 1);
      return;
    }
    const started = performance.now();
    let handle = 0;
    const step = () => {
      const phase = ((performance.now() - started) % LOOP_MS) / LOOP_MS;
      const sweep = 1 - Math.abs(2 * phase - 1);
      setFrame(Math.round(sweep * (projected.frames.length - 1)));
      handle = window.requestAnimationFrame(step);
    };
    handle = window.requestAnimationFrame(step);
    return () => window.cancelAnimationFrame(handle);
  }, [projected]);
  const current = projected.frames[Math.min(frame, projected.frames.length - 1)];
  const gnb = preview.nodes.find((node) => node.kind === "gnb");
  const ueNodes = preview.nodes.filter((node) => node.kind === "ue");
  const tower = current === undefined || gnb === undefined
    ? undefined
    : current.nodes[gnb.id];
  return (
    <svg
      className="screen scenario-preview"
      viewBox={`0 0 ${VIEWPORT.width} ${VIEWPORT.height}`}
      role="img"
      aria-label={`Scenario preview: ${label}`}
    >
      {Object.entries(projected.tracks).map(([id, points]) => (
        <polyline
          key={id}
          points={polyline(points)}
          fill="none"
          stroke="#2a2d36"
          strokeDasharray="3 4"
        />
      ))}
      {(current?.links ?? []).map((link, index) => (
        <line
          key={index}
          x1={link.from.x}
          y1={link.from.y}
          x2={link.to.x}
          y2={link.to.y}
          stroke="#22c55e55"
          strokeWidth={1.5}
        />
      ))}
      {tower === undefined ? null : (
        <>
          <circle cx={tower.x} cy={tower.y} r={8} fill="#22c55e" />
          <circle cx={tower.x} cy={tower.y} r={3} fill="#07130c" />
        </>
      )}
      {current === undefined
        ? null
        : ueNodes.map((ue) => {
          const point = current.nodes[ue.id];
          return point === undefined
            ? null
            : <circle key={ue.id} cx={point.x} cy={point.y} r={6} fill="#c6c8ce" />;
        })}
    </svg>
  );
}
