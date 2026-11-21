import { execFile } from "node:child_process";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { slsBin } from "../fixtures/server";

/// The versioned fixture of a historical schema-1 ingredient record in its
/// terminal failed state, seeded directly into the project store: the
/// retired configuration admission once produced these through the public
/// API, and the UI suites still need failed rows for the state filters and
/// pagination. The record text is patched, never re-serialized: the server
/// re-resolves the stored configuration and requires its numbers in the
/// engine's decimal form.
const FAILED_ELEMENT_FIXTURE = fileURLToPath(
  new URL(
    "../../../../sls-server/tests/fixtures/persisted-failed-element.json",
    import.meta.url,
  ),
);

async function failedElementRecord(
  id: string,
  projectId: string,
  admissionSequence: number,
): Promise<string> {
  const template = await readFile(FAILED_ELEMENT_FIXTURE, "utf8");
  return template
    .replace("7a1d0000-0000-4000-8000-000000000001", id)
    .replace("de7a0c1d-910c-4c9c-9015-f333d01d9e45", projectId)
    .replace("\"admission_sequence\": 17", `"admission_sequence": ${admissionSequence}`);
}

/// Seed `count` terminal failed ingredient records into the opened project's
/// job store, returning their ids. Each record is published through a
/// pending file and an atomic rename, mirroring the server's own record
/// publication, so a concurrent listing never observes a partial record.
export async function seedFailedJobs(
  projectDir: string,
  projectId: string,
  count: number,
): Promise<string[]> {
  const jobs = join(projectDir, ".sls", "jobs");
  await mkdir(jobs, { recursive: true });
  const ids: string[] = [];
  for (let index = 0; index < count; index += 1) {
    const id = `7a1d0000-0000-4000-8000-${String(index + 1).padStart(12, "0")}`;
    const pending = join(jobs, `${id}.pending`);
    await writeFile(pending, await failedElementRecord(id, projectId, index + 1));
    await rename(pending, join(jobs, id));
    ids.push(id);
  }
  return ids;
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
    if (body.items === undefined) {
      throw new Error(`listing returned ${response.status}: ${JSON.stringify(body)}`);
    }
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
