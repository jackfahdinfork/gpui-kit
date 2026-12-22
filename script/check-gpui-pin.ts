#!/usr/bin/env bun
/**
 * Keep the standalone runtime, Fast and the Kit macro facade aligned.
 * Run: bun script/check-gpui-pin.ts [path/to/Cargo.toml]
 */
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

const manifestPath = process.argv[2] ?? join(resolve(import.meta.dir, ".."), "Cargo.toml");
const manifest = Bun.TOML.parse(readFileSync(manifestPath, "utf8")) as {
  workspace?: { dependencies?: Record<string, string | { package?: string; version?: string; git?: string; rev?: string }> };
};
const deps = Object.entries(manifest.workspace?.dependencies ?? {}).map(([alias, spec]) =>
  typeof spec === "string"
    ? { alias, pkg: alias, version: spec }
    : { alias, pkg: spec.package ?? alias, version: spec.version, git: spec.git, rev: spec.rev },
);

const runtime = ["gpui", "gpui-macros", "gpui_platform", "gpui_platform_apple", "gpui_platform_web", "gpui_sum_tree"];
const errors: string[] = [];

const fast = ["gpui-fast", "gpui-fast-platform", "gpui-fast-web"];
for (const pkg of [...runtime, ...fast, "gpui-pre-macros"]) {
  if (!deps.some((dep) => dep.pkg === pkg)) errors.push(`missing the exact pin for ${pkg}`);
}

function checkFamily(label: string, members: typeof deps) {
  const versions = new Set<string>();
  for (const { alias, pkg, version } of members) {
    if (version === undefined || !/^=\d+\.\d+\.\d+$/.test(version)) {
      errors.push(`${alias} must pin ${pkg} to an exact =x.y.z release`);
    } else if (pkg !== "gpui-pre-reqwest") {
      // The separately published reqwest fork has its own version line.
      versions.add(version);
    }
  }
  if (versions.size > 1) {
    errors.push(`${label} pins disagree: ${[...versions].join(", ")}`);
  }
}

const native = deps.filter((dep) => runtime.includes(dep.pkg));
checkFamily("Standalone GPUI", native);
const revision = native.find((dep) => dep.pkg === "gpui")?.rev;
for (const { alias, git, rev } of native) {
  if (git !== "https://github.com/jackfahdinfork/gpui" || !/^[0-9a-f]{40}$/.test(rev ?? "") || rev !== revision) {
    errors.push(`${alias} must use the same full revision of jackfahdinfork/gpui as gpui`);
  }
}
checkFamily("Fast", deps.filter((dep) => fast.includes(dep.pkg)));
checkFamily("Snapshot compatibility", deps.filter((dep) => dep.pkg.startsWith("gpui-pre")));

for (const pkg of ["gpui-pre", "gpui-pre-platform", "gpui-pre-apple", "gpui-pre-web"]) {
  if (deps.some((dep) => dep.pkg === pkg)) errors.push(`legacy GPUI runtime pin: ${pkg}`);
}

if (errors.length > 0) {
  for (const error of errors) console.error(`::error file=Cargo.toml::${error}`);
  process.exit(1);
}
console.log("Cargo.toml pins standalone GPUI, Fast and the Kit facade consistently");
