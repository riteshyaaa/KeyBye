import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const cargo = (...args) => execFileSync("cargo", args, {
  cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024,
});
const target = "x86_64-pc-windows-msvc";
const metadata = JSON.parse(cargo("metadata", "--format-version", "1",
  "--locked", "--filter-platform", target));
const tree = new Set(cargo("tree", "--locked", "--target", target,
  "-p", "keybye-desktop", "--edges", "normal", "--prefix", "none")
  .split(/\r?\n/).map(line => line.split(" ").slice(0, 2).join(" ")));

const sections = [];
function collect(dir, name, license) {
  const files = readdirSync(dir, { withFileTypes: true })
    .filter(f => f.isFile() && /^(license|licence|copying|notice)([-_.]|$)/i.test(f.name));
  if (!files.length) {
    const reference = {
      "alloc-stdlib": "See alloc-no-stdlib (Dropbox, Inc.) in this file.",
      "dasp_sample": "See Apache License 2.0 in TinyASR-runtime.txt.",
      "selectors": "MPL 2.0: https://mozilla.org/MPL/2.0/\nSource: https://crates.io/crates/selectors/0.41.0",
    }[name.split(" ")[0]] ?? (name.startsWith("webview2-com") && "See WebView2-rs.txt.");
    if (!reference) throw Error("Review missing license for " + name);
    sections.push([name, license, reference].join("\n"));
    return;
  }
  sections.push([name, license, ...files.map(f => readFileSync(join(dir, f.name), "utf8"))].join("\n"));
}

for (const pkg of metadata.packages) {
  const id = pkg.name + " v" + pkg.version;
  if (pkg.source && tree.has(id)) collect(dirname(pkg.manifest_path), id, pkg.license);
}
const desktop = join(root, "apps/desktop");
const lock = JSON.parse(readFileSync(join(desktop, "package-lock.json"), "utf8"));
for (const [path, pkg] of Object.entries(lock.packages)) {
  if (path && !pkg.dev) collect(join(desktop, path), path.slice(13) + " " + pkg.version, pkg.license);
}
writeFileSync(join(root, "licenses/Dependencies.txt"), sections.join("\n\n--------\n\n"));
