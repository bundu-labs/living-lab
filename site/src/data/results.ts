import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

export interface Result {
  schema_version: string;
  experiment: string;
  run_id: string;
  title: string;
  run_at: string;
  status: "positive" | "negative" | "inconclusive";
  source_revisions: { repository: string; revision: string; description: string }[];
  environment: { os: string; arch: string; toolchain: string; browser?: string; notes?: string };
  methodology: string;
  expected: string;
  observed: string;
  evidence: { kind: string; location: string; description: string }[];
  limitations: string[];
  supersedes?: string[];
  file: string;
}

const dir = join(process.cwd(), "..", "results");

function walk(d: string, out: string[] = []): string[] {
  for (const name of readdirSync(d).sort()) {
    const p = join(d, name);
    if (statSync(p).isDirectory()) walk(p, out);
    else if (name.endsWith(".json")) out.push(p);
  }
  return out;
}

export function allResults(): Result[] {
  return walk(dir).map((p) => ({
    ...(JSON.parse(readFileSync(p, "utf8")) as Omit<Result, "file">),
    file: p.slice(dir.length - "results".length),
  }));
}

export const byExperiment = (id: string) => allResults().filter((r) => r.experiment === id);
