import { type ChildProcess, spawn } from "node:child_process";
import * as fs from "node:fs";
import { createServer } from "node:net";
import * as path from "node:path";

export type OwnedServer = {
  baseUrl: string;
  serverId: string;
  stop: () => Promise<void>;
  /** Kill the server process group without the graceful shutdown request. */
  kill: () => Promise<void>;
};

const POLL_MS = 100;
const STARTUP_BUDGET_MS = 15_000;
const SHUTDOWN_BUDGET_MS = 3_000;

export function slsBin(): string {
  const binary = process.env.SLS_BIN;
  if (binary === undefined || binary.length === 0) {
    throw new Error("SLS_BIN must point at the built sls binary");
  }
  return binary;
}

export async function freePort(): Promise<number> {
  const probe = createServer();
  await new Promise<void>((resolve, reject) => {
    probe.once("error", reject);
    probe.listen(0, "127.0.0.1", () => resolve());
  });
  const address = probe.address();
  if (address === null || typeof address === "string") {
    throw new Error("ephemeral port probe returned no address");
  }
  const { port } = address;
  await new Promise<void>((resolve, reject) => {
    probe.close((error) => (error === undefined ? resolve() : reject(error)));
  });
  return port;
}

async function pollUntil<T>(
  budgetMs: number,
  step: () => Promise<T | undefined>,
): Promise<T> {
  const deadline = Date.now() + budgetMs;
  for (;;) {
    const value = await step();
    if (value !== undefined) {
      return value;
    }
    if (Date.now() >= deadline) {
      throw new Error(`condition not met within ${budgetMs} ms`);
    }
    await new Promise((resolve) => setTimeout(resolve, POLL_MS));
  }
}

type ServiceRecord = { port: number; server_id: string };

async function publishedRecord(runtimeDir: string): Promise<ServiceRecord | undefined> {
  try {
    const parsed: unknown = JSON.parse(
      fs.readFileSync(path.join(runtimeDir, "server.json"), "utf8"),
    );
    if (
      typeof parsed === "object" && parsed !== null
      && typeof (parsed as ServiceRecord).port === "number"
      && typeof (parsed as ServiceRecord).server_id === "string"
    ) {
      return parsed as ServiceRecord;
    }
  } catch {
    // Not published yet; keep polling.
  }
  return undefined;
}

async function healthy(baseUrl: string, serverId: string): Promise<boolean> {
  try {
    const response = await fetch(`${baseUrl}/v1/health`, {
      signal: AbortSignal.timeout(POLL_MS * 2),
    });
    if (response.status !== 200) {
      return false;
    }
    const body: unknown = await response.json();
    return (
      typeof body === "object" && body !== null
      && (body as { server_id?: unknown }).server_id === serverId
    );
  } catch {
    return false;
  }
}

type Spawned = {
  child: ChildProcess;
  log: () => string;
  exited: Promise<void>;
  killGroup: () => void;
};

function spawnSls(
  args: string[],
  directories: { projectDir: string; runtimeDir: string },
  extraEnv: NodeJS.ProcessEnv,
): Spawned {
  let buffered = "";
  const inherited = { ...process.env };
  // An inherited override would defeat the server.toml under test.
  delete inherited.SLS_PORT;
  const env: NodeJS.ProcessEnv = {
    ...inherited,
    SLS_RUNTIME_DIR: directories.runtimeDir,
    ...extraEnv,
  };
  const child = spawn(slsBin(), args, {
    cwd: directories.projectDir,
    env,
    stdio: ["ignore", "pipe", "pipe"],
    detached: true,
  });
  const collect = (chunk: unknown) => {
    buffered += String(chunk);
    if (buffered.length > 16_384) {
      buffered = buffered.slice(-16_384);
    }
  };
  child.stdout?.on("data", collect);
  child.stderr?.on("data", collect);
  const exited = new Promise<void>((resolve) => child.once("exit", () => resolve()));
  return {
    child,
    log: () => buffered,
    exited,
    killGroup: () => {
      if (child.pid !== undefined) {
        try {
          process.kill(-child.pid, "SIGKILL");
        } catch {
          // The group is already gone.
        }
      }
    },
  };
}

async function stopSpawned(spawned: Spawned, baseUrl?: string): Promise<void> {
  if (baseUrl !== undefined) {
    try {
      await fetch(`${baseUrl}/v1/server/shutdown`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: "{}",
        signal: AbortSignal.timeout(SHUTDOWN_BUDGET_MS),
      });
    } catch {
      // The listener is already draining or dead.
    }
  }
  const drained = Promise.race([
    spawned.exited,
    new Promise<void>((resolve) => setTimeout(resolve, SHUTDOWN_BUDGET_MS)),
  ]);
  spawned.killGroup();
  await drained;
}

export type UiLaunch = {
  baseUrl: string;
  announced: string;
  opened: string;
  serverId: string;
  stop: () => Promise<void>;
  kill: () => Promise<void>;
};

export async function startUi(options: {
  projectDir: string;
  runtimeDir: string;
  stubDir: string;
  port?: number;
}): Promise<UiLaunch> {
  fs.mkdirSync(options.stubDir, { recursive: true, mode: 0o700 });
  const opener = process.platform === "darwin" ? "open" : "xdg-open";
  const openerPath = path.join(options.stubDir, opener);
  fs.writeFileSync(
    openerPath,
    "#!/bin/sh\nprintf '%s\\n' \"$1\"\n",
    { mode: 0o755 },
  );
  fs.mkdirSync(options.runtimeDir, { recursive: true, mode: 0o700 });
  fs.writeFileSync(
    path.join(options.runtimeDir, "server.toml"),
    `port = ${options.port ?? 0}\n`,
  );
  const spawned = spawnSls(["ui"], options, {
    PATH: `${options.stubDir}${path.delimiter}${process.env.PATH ?? ""}`,
  });
  try {
    const deadline = Date.now() + STARTUP_BUDGET_MS;
    let opened: string | undefined;
    for (;;) {
      const match = /^http:\/\/localhost:\d+$/m.exec(spawned.log());
      if (match !== null) {
        opened = match[0];
        break;
      }
      if (Date.now() >= deadline) {
        throw new Error(`the browser stub never echoed the URL\n${spawned.log()}`);
      }
      await new Promise((resolve) => setTimeout(resolve, POLL_MS));
    }
    const announced = /^Aestra UI: (http:\/\/localhost:\d+)$/m.exec(spawned.log());
    await Promise.race([
      spawned.exited,
      new Promise<void>((resolve) => setTimeout(resolve, SHUTDOWN_BUDGET_MS)),
    ]);
    const record = await pollUntil(STARTUP_BUDGET_MS, () => publishedRecord(options.runtimeDir));
    await pollUntil(
      STARTUP_BUDGET_MS,
      async () =>
        (await healthy(`http://localhost:${record.port}`, record.server_id))
          ? record
          : undefined,
    );
    let stopped = false;
    return {
      baseUrl: `http://localhost:${record.port}`,
      announced: announced?.[0] ?? "",
      opened: opened ?? "",
      serverId: record.server_id,
      stop: async () => {
        if (stopped) {
          return;
        }
        stopped = true;
        await stopSpawned(spawned, `http://localhost:${record.port}`);
      },
      kill: async () => {
        if (stopped) {
          return;
        }
        stopped = true;
        await stopSpawned(spawned);
      },
    };
  } catch (cause) {
    await stopSpawned(spawned);
    throw new Error(
      `sls ui failed to launch: ${
        cause instanceof Error ? cause.message : String(cause)
      }\n${spawned.log()}`,
    );
  }
}

export async function startServer(options: {
  projectDir: string;
  runtimeDir: string;
  port?: number; // "0" → ephemeral (default); a fixed port for origin-stability cases like A4
  env?: NodeJS.ProcessEnv;
}): Promise<OwnedServer> {
  fs.mkdirSync(options.runtimeDir, { recursive: true, mode: 0o700 });
  fs.writeFileSync(
    path.join(options.runtimeDir, "server.toml"),
    `port = ${options.port ?? 0}\n`,
  );
  // A restart on the same fixed port can race the previous listener's TIME_WAIT
  // sockets: only a bind-conflict boot is retried, and only after the previous
  // listener is observed to be gone (event-based wait, never a fixed sleep).
  const fixed = options.port !== undefined && options.port !== 0;
  const attempts = fixed ? 8 : 1;
  let lastCause: unknown = null;
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    // A killed boot leaves its record behind; this runtime is exclusively
    // ours, so a stale record must not satisfy the readiness poll.
    fs.rmSync(path.join(options.runtimeDir, "server.json"), { force: true });
    if (attempt > 0) {
      fs.writeFileSync(
        path.join(options.runtimeDir, "server.toml"),
        `port = ${options.port}\n`,
      );
      await pollUntil(PORT_RELEASE_BUDGET_MS, async () => {
        try {
          await fetch(`http://localhost:${options.port}/v1/health`, {
            signal: AbortSignal.timeout(POLL_MS * 2),
          });
          return undefined; // Something still answers; keep waiting.
        } catch {
          return true; // Connection refused: the previous listener is gone.
        }
      });
    }
    try {
      return await boot(options);
    } catch (cause) {
      if (!fixed || !isBindConflict(cause)) {
        throw cause;
      }
      lastCause = cause;
    }
  }
  throw lastCause instanceof Error ? lastCause : new Error(String(lastCause));
}

const PORT_RELEASE_BUDGET_MS = 60_000;

function isBindConflict(cause: unknown): boolean {
  const text = cause instanceof Error ? `${cause.message}\n${cause.stack ?? ""}` : String(cause);
  return text.includes("cannot bind") || text.includes("EADDRINUSE");
}

async function boot(options: {
  projectDir: string;
  runtimeDir: string;
  env?: NodeJS.ProcessEnv;
}): Promise<OwnedServer> {
  const spawned = spawnSls(["server", "serve"], options, options.env ?? {});
  let dead = false;
  void spawned.exited.then(() => {
    dead = true;
  });
  const live = <T>(value: T | undefined): T | undefined => {
    if (dead) {
      throw new Error(`the server process exited during startup\n${spawned.log()}`);
    }
    return value;
  };
  try {
    const record = await pollUntil(
      STARTUP_BUDGET_MS,
      async () => live(await publishedRecord(options.runtimeDir)),
    );
    const baseUrl = `http://localhost:${record.port}`;
    await pollUntil(
      STARTUP_BUDGET_MS,
      async () => live((await healthy(baseUrl, record.server_id)) ? record : undefined),
    );
    let stopped = false;
    return {
      baseUrl,
      serverId: record.server_id,
      stop: async () => {
        if (stopped) {
          return;
        }
        stopped = true;
        await stopSpawned(spawned, baseUrl);
      },
      kill: async () => {
        if (stopped) {
          return;
        }
        stopped = true;
        await stopSpawned(spawned);
      },
    };
  } catch (cause) {
    await stopSpawned(spawned);
    throw new Error(
      `server failed to start: ${
        cause instanceof Error ? cause.message : String(cause)
      }\n${spawned.log()}`,
    );
  }
}
