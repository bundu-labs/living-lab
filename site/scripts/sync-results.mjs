// Copies the repository's machine-readable results and schema into public/
// so they are served unchanged at /results/** and /schemas/**. Build tooling only.
import { cpSync, mkdirSync, rmSync, existsSync, readdirSync, writeFileSync, statSync } from "node:fs";
import { join } from "node:path";

const root = new URL("../../", import.meta.url).pathname;
const pub = new URL("../public/", import.meta.url).pathname;

for (const dir of ["results", "schemas"]) {
  rmSync(join(pub, dir), { recursive: true, force: true });
  cpSync(join(root, dir), join(pub, dir), { recursive: true });
}

// An index of every result file, so machines need not crawl directories.
const files = [];
const walk = (d, rel) => {
  for (const name of readdirSync(d).sort()) {
    const p = join(d, name);
    if (statSync(p).isDirectory()) walk(p, `${rel}/${name}`);
    else if (name.endsWith(".json")) files.push(`${rel}/${name}`);
  }
};
if (existsSync(join(pub, "results"))) walk(join(pub, "results"), "/results");
mkdirSync(join(pub, "results"), { recursive: true });
writeFileSync(
  join(pub, "results", "index.json"),
  JSON.stringify({ schema: "/schemas/experiment-result.v1.schema.json", results: files }, null, 2) + "\n",
);
console.log(`synced ${files.length} result file(s)`);
