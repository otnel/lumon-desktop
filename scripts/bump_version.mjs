#!/usr/bin/env node
// Bump or verify the LUMON Desktop release version across Cargo metadata and
// the current-version references in docs/skills.
//
// Usage:
//   node scripts/bump_version.mjs --check
//   node scripts/bump_version.mjs patch|minor|major [--dry-run]
//   node scripts/bump_version.mjs --version 0.6.0 [--date YYYY-MM-DD] [--dry-run]
//
// `Cargo.toml` is the single source of truth. The script updates Cargo.lock
// entries for workspace packages, current-version strings in docs and both
// skill mirrors, and requires the top CHANGELOG.md section to match the target
// version (write the release notes first; it never rewrites historical notes).

import fs from "node:fs";
import path from "node:path";

const root = process.cwd();
const args = process.argv.slice(2);

function fail(message) {
  console.error(`error: ${message}`);
  process.exit(1);
}

function parseArgs(argv) {
  const opts = { check: false, dryRun: false, version: null, date: null, kind: null, help: false };
  for (let i = 0; i < argv.length; i += 1) {
    const a = argv[i];
    if (a === "--check") opts.check = true;
    else if (a === "--dry-run") opts.dryRun = true;
    else if (a === "--help" || a === "-h") opts.help = true;
    else if (a === "--version" || a === "--date") {
      const value = argv[i + 1];
      if (!value || value.startsWith("--")) fail(`missing value for ${a}`);
      if (a === "--version") opts.version = value.trim();
      else opts.date = value.trim();
      i += 1;
    } else if (a === "patch" || a === "minor" || a === "major") {
      if (opts.kind) fail("only one bump kind may be given");
      opts.kind = a;
    } else {
      fail(`unknown argument: ${a}`);
    }
  }
  return opts;
}

function read(rel) {
  return fs.readFileSync(path.join(root, rel), "utf8");
}

function write(rel, text, changed) {
  if (changed) fs.writeFileSync(path.join(root, rel), text, "utf8");
}

function sectionVersion(toml, section) {
  const start = toml.indexOf(`[${section}]`);
  if (start === -1) throw new Error(`missing [${section}] in Cargo.toml`);
  const rest = toml.slice(start + section.length + 2);
  const next = rest.search(/\n\[/);
  const body = next === -1 ? rest : rest.slice(0, next);
  const match = body.match(/^version\s*=\s*"([^"]+)"/m);
  if (!match) throw new Error(`missing version in [${section}]`);
  return match[1];
}

function replaceSectionVersion(toml, section, from, to) {
  const marker = `[${section}]`;
  const start = toml.indexOf(marker);
  if (start === -1) throw new Error(`missing [${section}] in Cargo.toml`);
  const restStart = start + marker.length;
  const rest = toml.slice(restStart);
  const next = rest.search(/\n\[/);
  const body = next === -1 ? rest : rest.slice(0, next);
  const tail = next === -1 ? "" : rest.slice(next);
  const needle = `version = "${from}"`;
  if (!body.includes(needle)) throw new Error(`[${section}] does not contain ${needle}`);
  return toml.slice(0, restStart) + body.replace(needle, `version = "${to}"`) + tail;
}

function semverParts(version) {
  const match = version.match(/^(\d+)\.(\d+)\.(\d+)$/);
  if (!match) throw new Error(`unsupported version (expected X.Y.Z): ${version}`);
  return match.slice(1).map(Number);
}

function compareSemver(a, b) {
  const pa = semverParts(a);
  const pb = semverParts(b);
  for (let i = 0; i < 3; i += 1) {
    if (pa[i] !== pb[i]) return pa[i] < pb[i] ? -1 : 1;
  }
  return 0;
}

function bumpVersion(current, kind) {
  const [major, minor, patch] = semverParts(current);
  if (kind === "major") return `${major + 1}.0.0`;
  if (kind === "minor") return `${major}.${minor + 1}.0`;
  return `${major}.${minor}.${patch + 1}`;
}

function majorMinor(version) {
  const [major, minor] = semverParts(version);
  return `${major}.${minor}`;
}

const opts = parseArgs(args);
if (opts.help) {
  console.log("Usage: node scripts/bump_version.mjs --check | patch|minor|major | --version X.Y.Z [--date YYYY-MM-DD] [--dry-run]");
  process.exit(0);
}
if (opts.check && (opts.kind || opts.version)) fail("--check cannot be combined with a bump target");
if (opts.kind && opts.version) fail("give either a bump kind or --version, not both");
if (!opts.check && !opts.kind && !opts.version) fail("missing bump target (patch|minor|major or --version X.Y.Z)");

let cargo = read("Cargo.toml");
let current;
try {
  const packageVersion = sectionVersion(cargo, "package");
  const workspaceVersion = sectionVersion(cargo, "workspace.package");
  if (packageVersion !== workspaceVersion) {
    fail(`Cargo.toml [package].version (${packageVersion}) != [workspace.package].version (${workspaceVersion})`);
  }
  current = packageVersion;
} catch (error) {
  fail(error.message);
}

const target = opts.check ? current : opts.version || bumpVersion(current, opts.kind);
if (!/^\d+\.\d+\.\d+$/.test(target)) fail(`invalid target version (expected X.Y.Z): ${target}`);
if (!opts.check && compareSemver(target, current) <= 0) fail(`target ${target} must be newer than current ${current}`);
if (opts.date && !/^\d{4}-\d{2}-\d{2}$/.test(opts.date)) fail(`invalid --date (expected YYYY-MM-DD): ${opts.date}`);

const changes = [];
function edit(rel, pairs) {
  let text = read(rel);
  let changed = false;
  for (const [from, to, label] of pairs) {
    const candidates = [from, from.replace(/\n/g, "\r\n"), from.replace(/\r\n/g, "\n")];
    const matched = candidates.find((candidate) => text.includes(candidate));
    if (!matched) {
      fail(`${rel}: missing expected current-version reference (${label || JSON.stringify(from)})`);
    }
    const eol = matched.includes("\r\n") ? "\r\n" : "\n";
    const replacement = to.replace(/\r?\n/g, eol);
    if (matched !== replacement) {
      text = text.split(matched).join(replacement);
      changed = true;
    }
  }
  if (changed) {
    changes.push(rel);
    write(rel, text, !opts.dryRun);
  }
}

// Cargo metadata.
if (current !== target) {
  cargo = replaceSectionVersion(cargo, "workspace.package", current, target);
  cargo = replaceSectionVersion(cargo, "package", current, target);
  changes.push("Cargo.toml");
  write("Cargo.toml", cargo, !opts.dryRun);
}

// Workspace package names from root + member Cargo.tomls.
const memberNames = new Set();
{
  const match = cargo.match(/^\[workspace\][\s\S]*?members\s*=\s*\[([\s\S]*?)\]/m);
  const members = match ? [...match[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]) : ["."];
  for (const member of members) {
    const cargoRel = member === "." ? "Cargo.toml" : path.join(member, "Cargo.toml");
    const toml = read(cargoRel);
    const packageStart = toml.indexOf("[package]");
    const packageBody = packageStart === -1 ? "" : toml.slice(packageStart + 9).split(/\n\[/)[0];
    const name = packageBody.match(/^name\s*=\s*"([^"]+)"/m);
    if (!name) fail(`${cargoRel}: missing [package].name`);
    memberNames.add(name[1]);
  }
}
{
  let lock = read("Cargo.lock");
  let changed = false;
  for (const name of memberNames) {
    const needle = `name = "${name}"\r\nversion = "${current}"`;
    const needleLf = `name = "${name}"\nversion = "${current}"`;
    if (lock.includes(needle)) {
      lock = lock.replace(needle, `name = "${name}"\r\nversion = "${target}"`);
      changed = true;
    } else if (lock.includes(needleLf)) {
      lock = lock.replace(needleLf, `name = "${name}"\nversion = "${target}"`);
      changed = true;
    } else {
      // In check mode the lock may already have a mismatched version; report it.
      const any = lock.match(new RegExp(`name = "${name}"\\r?\\nversion = "([^"]+)"`));
      if (any && any[1] !== current) fail(`Cargo.lock: ${name} is ${any[1]}, expected ${current}`);
      fail(`Cargo.lock: missing entry for ${name}`);
    }
  }
  if (changed) {
    changes.push("Cargo.lock");
    write("Cargo.lock", lock, !opts.dryRun);
  }
}

const mmCurrent = majorMinor(current);
const mmTarget = majorMinor(target);

edit("AGENTS.md", [
  [`Current version is ${current};`, `Current version is ${target};`],
  [`current version ${current}.`, `current version ${target}.`],
]);
edit("DESIGN.md", [
  [`Current version is **${current}**`, `Current version is **${target}**`],
  [`currently \`${current}\``, `currently \`${target}\``],
]);
edit("CLAUDE.md", [
  [`Current version: **${current}**`, `Current version: **${target}**`],
  [`Current version is ${current}.`, `Current version is ${target}.`],
]);
edit("README.md", [
  [`- **Current version:** \`${current}\``, `- **Current version:** \`${target}\``],
  [`Current version: \`${current}\`; official releases`, `Current version: \`${target}\`; official releases`],
  [`\`git tag v${current} && git push origin v${current}\``, `\`git tag v${target} && git push origin v${target}\``],
]);
edit("docs/LICENSING.md", [
  [`the package sets version \`${current}\``, `the package sets version \`${target}\``],
  [`shared Fleet crate version \`${current}\``, `shared Fleet crate version \`${target}\``],
  [`(\`${current}\` for the desktop and Fleet crates)`, `(\`${target}\` for the desktop and Fleet crates)`],
]);
edit("docs/README.md", [
  [`the current \`Cargo.toml\` version is \`${current}\``, `the current \`Cargo.toml\` version is \`${target}\``],
]);
edit("docs/RELEASING.md", [
  [`the root \`Cargo.toml\` is \`${current}\``, `the root \`Cargo.toml\` is \`${target}\``],
  [`currently \`${current}\`)`, `currently \`${target}\`)`],
  [`the current root version is \`${current}\``, `the current root version is \`${target}\``],
]);
edit("SECURITY.md", [
  [`| ${mmCurrent}.x | Yes |`, `| ${mmTarget}.x | Yes |`],
  [`Security fixes target the **${mmCurrent}.x** line.`, `Security fixes target the **${mmTarget}.x** line.`],
]);
edit("scripts/README.md", [
  [`Current\nversion: \`${current}\``, `Current\nversion: \`${target}\``],
  [`--version ${current} --tag v${current}`, `--version ${target} --tag v${target}`],
  [`releases/download/v${current}`, `releases/download/v${target}`],
  [`current \`${current}\` version`, `current \`${target}\` version`],
]);
edit(".agents/skills/lumon-desktop-design/SKILL.md", [
  [`currently ${current})`, `currently ${target})`],
]);
edit(".agents/skills/lumon-desktop-engineering/SKILL.md", [
  [`Current version: \`${current}\``, `Current version: \`${target}\``],
]);

// Keep the .claude skill mirrors byte-identical.
for (const name of ["lumon-desktop-design", "lumon-desktop-engineering"]) {
  const agentPath = `.agents/skills/${name}/SKILL.md`;
  const claudePath = `.claude/skills/${name}/SKILL.md`;
  const agentText = read(agentPath);
  const claudeText = read(claudePath);
  if (agentText !== claudeText) {
    if (opts.check) fail(`${claudePath} differs from ${agentPath}`);
    write(claudePath, agentText, !opts.dryRun);
    changes.push(claudePath);
  }
}

// Changelog: require the target section at the top (or promote [Unreleased]).
{
  let changelog = read("CHANGELOG.md");
  const heading = changelog.match(/^## \[([^\]]+)\](?: - ([^\n]+))?/m);
  if (!heading) fail("CHANGELOG.md: missing version heading");
  if (heading[1] === "Unreleased") {
    if (opts.check) fail(`CHANGELOG.md: top section is still [Unreleased] (expected [${current}])`);
    if (!opts.date) fail("CHANGELOG.md: promoting [Unreleased] needs --date YYYY-MM-DD");
    changelog = changelog.replace(/^## \[Unreleased\].*$/m, `## [${target}] - ${opts.date}`);
    changes.push("CHANGELOG.md");
    write("CHANGELOG.md", changelog, !opts.dryRun);
  } else if (heading[1] !== target) {
    fail(`CHANGELOG.md: top section is [${heading[1]}], expected [${target}] (write the new release notes first)`);
  }
}

if (opts.check) {
  console.log(`version check ok: ${current}`);
  process.exit(0);
}

if (changes.length === 0) {
  console.log(`already at ${target}; no changes`);
} else {
  console.log(`${opts.dryRun ? "would update" : "updated"} ${target} (${changes.length} file${changes.length === 1 ? "" : "s"}):`);
  for (const file of [...new Set(changes)].sort()) console.log(`  ${file}`);
  if (!opts.dryRun) {
    console.log("next: review git diff, run tests, commit, push main, wait for CI, then tag v" + target);
  }
}
