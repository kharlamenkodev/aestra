import type { JobSummary } from "./api";

export function formatStamp(createdAt: string): string {
  const at = new Date(createdAt);
  const pad = (value: number): string => String(value).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())} ${
    pad(at.getHours())
  }:${pad(at.getMinutes())}`;
}

export function deriveName(job: JobSummary): string {
  const stamp = formatStamp(job.created_at);
  return job.scenario_label === undefined
    ? `Timeline — ${stamp}`
    : `${job.scenario_label} — ${stamp}`;
}

export function deriveLabel(job: JobSummary): string {
  return job.scenario_label ?? "Timeline";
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
