import { execFileSync } from "node:child_process";
import path from "node:path";

const MAX_BUFFER = 256 * 1024 * 1024;

function run(command, args, cwd) {
  const viaCmd = command === "pnpm" && process.platform === "win32";
  const [executable, finalArgs] = viaCmd ? ["cmd.exe", ["/d", "/s", "/c", command, ...args]] : [command, args];
  return execFileSync(executable, finalArgs, { cwd, encoding: "utf8", maxBuffer: MAX_BUFFER });
}


/** Crates that end up in the app: the normal dependencies of the shell, ours excluded. */
export function cargoDependencies(root) {
  const shell = path.join(root, "app", "src-tauri");
  const metadata = JSON.parse(run("cargo", ["metadata", "--format-version", "1", "--locked"], shell));
  const packages = new Map(metadata.packages.map((p) => [p.id, p]));
  const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));
  const reached = new Set();
  const visit = (id) => {
    if (reached.has(id)) return;
    reached.add(id);
    for (const dep of nodes.get(id).deps) {
      if (dep.dep_kinds.some((k) => k.kind === null)) visit(dep.pkg);
    }
  };
  visit(metadata.resolve.root);
  return [...reached]
    .map((id) => packages.get(id))
    .filter((p) => p.source !== null)
    .map((p) => ({ ecosystem: "cargo", name: p.name, version: p.version, license: p.license ?? null, dir: path.dirname(p.manifest_path) }));
}

function flattenNpm(dependencies, found) {
  for (const [name, info] of Object.entries(dependencies ?? {})) {
    found.set(`${name}@${info.version}`, { ecosystem: "npm", name, version: info.version, license: info.license ?? null, dir: info.path });
    flattenNpm(info.dependencies, found);
  }
  return found;
}

/** Packages that end up in the app's web part: the production dependencies only. */
export function npmDependencies(root) {
  const app = path.join(root, "app");
  const [project] = JSON.parse(run("pnpm", ["list", "--prod", "--depth", "Infinity", "--json", "--long"], app));
  return [...flattenNpm(project.dependencies, new Map()).values()];
}

const byCodeUnit = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** Sorted without locale rules, so every machine writes the same order. */
export function collectDependencies(root) {
  return [...cargoDependencies(root), ...npmDependencies(root)].sort(
    (a, b) => byCodeUnit(a.ecosystem, b.ecosystem) || byCodeUnit(a.name, b.name) || byCodeUnit(a.version, b.version),
  );
}
