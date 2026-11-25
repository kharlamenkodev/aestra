import type { ScenarioPreview } from "../api";

export type PreviewViewport = {
  width: number;
  height: number;
  padding: number;
};

export type PreviewPoint = {
  x: number;
  y: number;
};

export type PreviewLink = {
  from: PreviewPoint;
  to: PreviewPoint;
};

export type ProjectedFrame = {
  nodes: Record<string, PreviewPoint>;
  links: PreviewLink[];
};

export type ProjectedPreview = {
  frames: ProjectedFrame[];
  tracks: Record<string, PreviewPoint[]>;
};

type Plot = {
  left: number;
  top: number;
  width: number;
  height: number;
};

function horizontal(value: number, bounds: [number, number], plot: Plot): number {
  const span = bounds[1] - bounds[0];
  const ratio = span > 0 ? (value - bounds[0]) / span : 0.5;
  return plot.left + ratio * plot.width;
}

function vertical(value: number, bounds: [number, number], plot: Plot): number {
  const span = bounds[1] - bounds[0];
  const ratio = span > 0 ? (value - bounds[0]) / span : 0.5;
  return plot.top + (1 - ratio) * plot.height;
}

export function projectPreview(
  preview: ScenarioPreview,
  viewport: PreviewViewport,
): ProjectedPreview {
  const plot: Plot = {
    left: viewport.padding,
    top: viewport.padding,
    width: viewport.width - 2 * viewport.padding,
    height: viewport.height - 2 * viewport.padding,
  };
  const gnb = preview.nodes.find((node) => node.kind === "gnb");
  const ueNodes = preview.nodes.filter((node) => node.kind === "ue");
  const tracks: Record<string, PreviewPoint[]> = {};
  const frames = preview.frames.map((frame) => {
    const nodes: Record<string, PreviewPoint> = {};
    for (const node of preview.nodes) {
      const position = frame.nodes[node.id];
      if (position !== undefined) {
        nodes[node.id] = {
          x: horizontal(position[0], preview.bounds.x, plot),
          y: vertical(position[1], preview.bounds.y, plot),
        };
      }
    }
    for (const ue of ueNodes) {
      const point = nodes[ue.id];
      if (point !== undefined) {
        const track = tracks[ue.id] ?? [];
        track.push(point);
        tracks[ue.id] = track;
      }
    }
    const origin = gnb === undefined ? undefined : nodes[gnb.id];
    const links = origin === undefined
      ? []
      : ueNodes
        .map((ue) => nodes[ue.id])
        .filter((point): point is PreviewPoint => point !== undefined)
        .map((point) => ({ from: origin, to: point }));
    return { nodes, links };
  });
  return { frames, tracks };
}
