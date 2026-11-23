import type { JobDetail } from "../api";

function ueLabel(count: number): string {
  return `${count} UE${count === 1 ? "" : "s"}`;
}

function stamp(at: string, withDate: boolean): string {
  const date = new Date(at);
  const pad = (value: number): string => String(value).padStart(2, "0");
  const time = `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
  if (!withDate) {
    return time;
  }
  const months = [
    "Jan",
    "Feb",
    "Mar",
    "Apr",
    "May",
    "Jun",
    "Jul",
    "Aug",
    "Sep",
    "Oct",
    "Nov",
    "Dec",
  ];
  const month = months[date.getMonth()] ?? "";
  return `${month} ${date.getDate()}, ${date.getFullYear()} · ${time}`;
}

function deltaSeconds(laterAt: string, earlierAt: string): number {
  return Math.max(0, Math.round((Date.parse(laterAt) - Date.parse(earlierAt)) / 1000));
}

export function MetaGrid(
  { detail, projectRoot }: { detail: JobDetail; projectRoot: string },
) {
  const cards: { key: string; label: string; value: string }[] = [
    { key: "created", label: "CREATED", value: stamp(detail.created_at, true) },
  ];
  if (detail.started_at !== undefined) {
    cards.push({
      key: "started",
      label: "STARTED",
      value: `${stamp(detail.started_at, false)} · +${
        deltaSeconds(detail.started_at, detail.created_at)
      } s later`,
    });
  }
  if (detail.finished_at !== undefined) {
    cards.push({
      key: "finished",
      label: "FINISHED",
      value: `${stamp(detail.finished_at, false)} · +${
        deltaSeconds(detail.finished_at, detail.created_at)
      } s later`,
    });
  }
  if (
    detail.configuration.kind === "link.uma-los.timeline"
    && typeof detail.configuration.ue_count === "number"
  ) {
    cards.push({
      key: "ue-count",
      label: "UE COUNT",
      value: ueLabel(detail.configuration.ue_count),
    });
  }
  cards.push({ key: "project", label: "PROJECT", value: projectRoot });
  return (
    <div className="meta-grid">
      {cards.map((card) => (
        <div className="meta-card" key={card.key}>
          <div className="meta-label">{card.label}</div>
          <div className={`meta-value${card.key === "project" ? " mono" : ""}`}>{card.value}</div>
        </div>
      ))}
    </div>
  );
}
