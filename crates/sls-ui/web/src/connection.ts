import { ApiError } from "./api";

export type Connection = "ok" | "down" | "stopped";

export function nextConnectionOnFailure(
  current: Connection,
  cause: unknown,
): Connection {
  if (current === "stopped" || cause instanceof ApiError) {
    return current;
  }
  return "down";
}

export function nextConnectionOnRetrySuccess(current: Connection): Connection {
  return current === "down" ? "ok" : current;
}

export function describeCause(cause: unknown): string {
  return cause instanceof ApiError ? cause.detail : String(cause);
}

export function describeRefusal(cause: unknown): string {
  return cause instanceof ApiError ? cause.message : String(cause);
}

export function shortId(id: string): string {
  return `${id.slice(0, 4)}…${id.slice(-4)}`;
}
