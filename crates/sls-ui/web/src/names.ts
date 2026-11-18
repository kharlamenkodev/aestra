import type { JobSummary } from "./api";

export function formatStamp(createdAt: string): string {
  const at = new Date(createdAt);
  const pad = (value: number): string => String(value).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())} ${
    pad(at.getHours())
  }:${pad(at.getMinutes())}`;
}

export function deriveName(job: JobSummary, presetByJobId: Map<string, string>): string {
  const label = presetByJobId.get(job.id);
  const stamp = formatStamp(job.created_at);
  return label === undefined ? `Timeline — ${stamp}` : `${label} — ${stamp}`;
}

export function deriveLabel(job: JobSummary, presetByJobId: Map<string, string>): string {
  return presetByJobId.get(job.id) ?? "Timeline";
}

const MONTHS = [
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

export function formatShort(createdAt: string): string {
  const at = new Date(createdAt);
  const pad = (value: number): string => String(value).padStart(2, "0");
  return `${MONTHS.at(at.getMonth())} ${at.getDate()}, ${pad(at.getHours())}:${
    pad(at.getMinutes())
  }`;
}
