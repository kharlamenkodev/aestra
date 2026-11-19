import type { ServerInfo } from "../api";
import { shortId } from "../connection";

export function ServerFooter({ server }: { server: ServerInfo | null }) {
  if (server === null) {
    return null;
  }
  return (
    <footer className="server-footer">
      <span className="mono">{`localhost:${server.port}`}</span>
      {" · server "}
      <span className="mono">{shortId(server.server_id)}</span>
    </footer>
  );
}
