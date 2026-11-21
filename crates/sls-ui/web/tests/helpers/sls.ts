import { execFile } from "node:child_process";
import { slsBin } from "../fixtures/server";

const FAILED_ELEMENT_CONFIGURATION = JSON.stringify({
  schema_version: 1,
  kind: "antenna.element.evaluate",
  model: { id: "3gpp-element" },
  direction: { zenith_deg: -1, azimuth_deg: 0 },
});

const TINY_ELEMENT_CONFIGURATION = JSON.stringify({
  schema_version: 1,
  kind: "antenna.element.evaluate",
  model: { id: "3gpp-element" },
  direction: { zenith_deg: 122.5, azimuth_deg: 32.5 },
});

export async function submitTinyElementJob(
  baseUrl: string,
  projectId: string,
): Promise<string> {
  const response = await postJson(
    `${baseUrl}/v1/projects/${projectId}/jobs`,
    { configuration: JSON.parse(TINY_ELEMENT_CONFIGURATION) },
  );
  if (response.status !== 202) {
    throw new Error(`job admission failed with ${response.status}`);
  }
  const body = (await response.json()) as { id: string };
  return body.id;
}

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

export type ScenarioId = "move-away" | "perpendicular-crossing";

export async function launchScenarioJob(
  baseUrl: string,
  projectId: string,
  scenarioId: ScenarioId,
): Promise<string> {
  const response = await postJson(
    `${baseUrl}/v1/projects/${projectId}/scenarios/${scenarioId}/jobs`,
    {},
  );
  if (response.status !== 202) {
    throw new Error(`scenario launch failed with ${response.status}`);
  }
  const body = (await response.json()) as { id: string };
  return body.id;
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
