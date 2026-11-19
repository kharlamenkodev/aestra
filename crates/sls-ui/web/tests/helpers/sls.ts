import { execFile } from "node:child_process";
import { slsBin } from "../fixtures/server";

const FAILED_ELEMENT_CONFIGURATION = JSON.stringify({
  schema_version: 1,
  kind: "antenna.element.evaluate",
  model: { id: "3gpp-element" },
  direction: { zenith_deg: -1, azimuth_deg: 0 },
});

export type CliResult = { code: number; stdout: string; stderr: string };

export async function sls(
  args: string[],
  directories: { projectDir: string; runtimeDir: string },
): Promise<CliResult> {
  const env: NodeJS.ProcessEnv = { ...process.env };
  // An inherited override would defeat the server.toml under test.
  delete env.SLS_PORT;
  env.SLS_RUNTIME_DIR = directories.runtimeDir;
  return new Promise((resolve, reject) => {
    execFile(
      slsBin(),
      args,
      {
        cwd: directories.projectDir,
        env,
        timeout: 120_000,
      },
      (error, stdout, stderr) => {
        if (error === null) {
          resolve({ code: 0, stdout, stderr });
          return;
        }
        if (typeof error.code === "number") {
          resolve({ code: error.code, stdout, stderr });
          return;
        }
        // Spawn failures (ENOENT), signals, and timeouts are not exit codes.
        reject(error);
      },
    );
  });
}

async function postJson(url: string, body: unknown): Promise<Response> {
  return fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
}

export async function openProject(
  baseUrl: string,
  projectDir: string,
): Promise<string> {
  const response = await postJson(`${baseUrl}/v1/projects`, { root: projectDir });
  if (response.status !== 200 && response.status !== 201) {
    throw new Error(`open project failed with ${response.status}`);
  }
  const body = (await response.json()) as { id: string };
  return body.id;
}

export async function submitFailedJob(
  baseUrl: string,
  projectId: string,
): Promise<string> {
  const response = await postJson(
    `${baseUrl}/v1/projects/${projectId}/jobs`,
    { configuration: JSON.parse(FAILED_ELEMENT_CONFIGURATION) },
  );
  if (response.status !== 202) {
    throw new Error(`job admission failed with ${response.status}`);
  }
  const body = (await response.json()) as { id: string };
  return body.id;
}

export type PresetId = "move-away" | "perpendicular-crossing";

export async function admitTimelineJob(
  baseUrl: string,
  projectId: string,
  preset: PresetId,
): Promise<string> {
  const configuration: unknown = await (
    await fetch(`${baseUrl}/${preset}/configuration.json`)
  ).json();
  const response = await postJson(`${baseUrl}/v1/projects/${projectId}/jobs`, {
    configuration,
  });
  if (response.status !== 202) {
    throw new Error(`job admission failed with ${response.status}`);
  }
  const body = (await response.json()) as { id: string };
  return body.id;
}

export async function streamPresetTicks(
  baseUrl: string,
  projectId: string,
  jobId: string,
  preset: PresetId,
): Promise<void> {
  const ticks = await (await fetch(`${baseUrl}/${preset}/ticks.jsonl`)).text();
  const response = await fetch(
    `${baseUrl}/v1/projects/${projectId}/jobs/${jobId}/ticks`,
    {
      method: "POST",
      headers: {
        "Content-Type": "application/x-ndjson",
        "X-Tick-Count": String(ticks.trimEnd().split("\n").length),
      },
      body: ticks,
    },
  );
  if (!response.ok) {
    throw new Error(`tick streaming failed with ${response.status}`);
  }
}

export async function waitForTerminalJobs(
  baseUrl: string,
  projectId: string,
  count: number,
): Promise<void> {
  const deadline = Date.now() + 120_000;
  for (;;) {
    const response = await fetch(`${baseUrl}/v1/projects/${projectId}/jobs?limit=250`);
    const body = (await response.json()) as {
      items: { state: string }[];
    };
    const terminal =
      body.items.filter((job) => ["succeeded", "failed", "cancelled"].includes(job.state)).length;
    if (terminal >= count) {
      return;
    }
    if (Date.now() >= deadline) {
      throw new Error(`only ${terminal} of ${count} jobs reached a terminal state`);
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
}
