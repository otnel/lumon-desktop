#!/usr/bin/env node
// Sign the LUMON Desktop update manifest for a GitHub Release.
//
// Build:
//   UPDATE_SIGNING_KEY=<base64 PKCS8 Ed25519> node scripts/release_manifest.mjs build \
//     --version 0.2.2 --tag v0.2.2 \
//     --desktop dist/lumon-desktop.exe --fleet-node dist/fleet-node.exe \
//     --base-url https://github.com/otnel/lumon-desktop/releases/download/v0.2.2 \
//     --out dist/update
//
// Key generation (maintainers only; never commit the private key):
//   node scripts/release_manifest.mjs keygen
// Store PRIVATE_KEY_BASE64 as the GitHub Actions secret UPDATE_SIGNING_KEY and
// put UPDATE_PUBLIC_KEY_HEX into src/updater/verify.rs only when rotating the key.

import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

function parseArgs(argv) {
  const args = { _: [] };
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (token.startsWith("--")) {
      const key = token.slice(2);
      const next = argv[i + 1];
      if (next === undefined || next.startsWith("--")) {
        args[key] = true;
      } else {
        args[key] = next;
        i += 1;
      }
    } else {
      args._.push(token);
    }
  }
  return args;
}

function required(args, name) {
  const value = args[name];
  if (typeof value !== "string" || value.trim().length === 0) {
    throw new Error(`missing --${name}`);
  }
  return value.trim();
}

function sha256File(filePath) {
  return crypto.createHash("sha256").update(fs.readFileSync(filePath)).digest("hex");
}

function keygen() {
  const { publicKey, privateKey } = crypto.generateKeyPairSync("ed25519");
  const privateDer = privateKey.export({ format: "der", type: "pkcs8" });
  const publicSpki = publicKey.export({ format: "der", type: "spki" });
  const publicRaw = publicSpki.subarray(publicSpki.length - 32);
  console.log(`UPDATE_PUBLIC_KEY_HEX=${publicRaw.toString("hex")}`);
  console.log(`PRIVATE_KEY_BASE64=${privateDer.toString("base64")}`);
  console.log("Store PRIVATE_KEY_BASE64 as the GitHub secret UPDATE_SIGNING_KEY; never commit it.");
}

function build(args) {
  const version = required(args, "version");
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/.test(version)) {
    throw new Error(`invalid --version: ${version}`);
  }
  const tag = required(args, "tag");
  if (!/^v[0-9]/.test(tag)) throw new Error(`invalid --tag: ${tag}`);
  const desktopPath = required(args, "desktop");
  const fleetPath = required(args, "fleet-node");
  const runtimePath = typeof args.runtime === "string" ? args.runtime.trim() : null;
  const shellPath = typeof args.shell === "string" ? args.shell.trim() : null;
  if (shellPath && !runtimePath) throw new Error("--shell requires --runtime");
  const baseUrl = required(args, "base-url").replace(/\/+$/, "");
  const outDir = required(args, "out");
  const secret = process.env.UPDATE_SIGNING_KEY?.trim();
  if (!secret) throw new Error("UPDATE_SIGNING_KEY secret is missing");

  const requiredArtifacts = [
    ["desktop", desktopPath],
    ["fleet-node", fleetPath],
  ];
  if (runtimePath) requiredArtifacts.push(["runtime", runtimePath]);
  if (shellPath) requiredArtifacts.push(["shell", shellPath]);
  for (const [label, filePath] of requiredArtifacts) {
    if (!fs.existsSync(filePath) || !fs.statSync(filePath).isFile()) {
      throw new Error(`${label} artifact not found: ${filePath}`);
    }
  }

  let privateKey;
  try {
    privateKey = crypto.createPrivateKey({
      key: Buffer.from(secret, "base64"),
      format: "der",
      type: "pkcs8",
    });
  } catch {
    throw new Error("UPDATE_SIGNING_KEY is not valid base64 PKCS8 Ed25519 DER");
  }
  if (privateKey.asymmetricKeyType !== "ed25519") {
    throw new Error("UPDATE_SIGNING_KEY must be an Ed25519 key");
  }

  const desktop = {
    url: `${baseUrl}/lumon-desktop.exe`,
    sha256: sha256File(desktopPath),
    size: fs.statSync(desktopPath).size,
  };
  const fleetNode = {
    url: `${baseUrl}/fleet-node.exe`,
    sha256: sha256File(fleetPath),
    size: fs.statSync(fleetPath).size,
  };
  const manifest = {
    schema: 1,
    version,
    channel: "stable",
    publishedAt: new Date().toISOString(),
    notesUrl: `https://github.com/otnel/lumon-desktop/releases/tag/${tag}`,
    files: {
      "windows-x64": { desktop, fleetNode },
    },
  };
  const manifestBytes = Buffer.from(`${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  const signature = crypto.sign(null, manifestBytes, privateKey).toString("hex");

  fs.mkdirSync(outDir, { recursive: true });
  const manifestPath = path.join(outDir, "manifest.json");
  const signaturePath = path.join(outDir, "manifest.sig");
  fs.writeFileSync(manifestPath, manifestBytes);
  fs.writeFileSync(signaturePath, `${signature}\n`, "utf8");
  console.log(`manifest=${manifestPath}`);
  console.log(`signature=${signaturePath}`);
  console.log(`version=${version}`);
  console.log(`desktop_sha256=${desktop.sha256}`);
  console.log(`fleet_node_sha256=${fleetNode.sha256}`);

  // Schema 2 is read by the persistent native shell: it adds the versioned
  // runtime artifact that is hot-swapped without recreating the window, while
  // keeping schema 1 above for existing lumon-desktop.exe clients.
  if (runtimePath) {
    const runtime = {
      url: `${baseUrl}/lumon-runtime.exe`,
      sha256: sha256File(runtimePath),
      size: fs.statSync(runtimePath).size,
    };
    const windowsFiles = {
      runtime,
      desktop,
      fleetNode,
    };
    if (shellPath) {
      windowsFiles.shell = {
        url: `${baseUrl}/lumon-shell.exe`,
        sha256: sha256File(shellPath),
        size: fs.statSync(shellPath).size,
      };
    }
    const manifestV2 = {
      schema: 2,
      version,
      channel: "stable",
      publishedAt: new Date().toISOString(),
      notesUrl: `https://github.com/otnel/lumon-desktop/releases/tag/${tag}`,
      files: {
        "windows-x64": windowsFiles,
      },
    };
    const manifestV2Bytes = Buffer.from(`${JSON.stringify(manifestV2, null, 2)}\n`, "utf8");
    const signatureV2 = crypto.sign(null, manifestV2Bytes, privateKey).toString("hex");
    fs.writeFileSync(path.join(outDir, "manifest-v2.json"), manifestV2Bytes);
    fs.writeFileSync(path.join(outDir, "manifest-v2.sig"), `${signatureV2}\n`, "utf8");
    console.log(`manifest_v2=${path.join(outDir, "manifest-v2.json")}`);
    console.log(`signature_v2=${path.join(outDir, "manifest-v2.sig")}`);
    console.log(`runtime_sha256=${runtime.sha256}`);
    if (shellPath) console.log(`shell_sha256=${windowsFiles.shell.sha256}`);
  }
}

const args = parseArgs(process.argv.slice(2));
const command = args._[0];
try {
  if (command === "keygen") {
    keygen();
  } else if (command === "build") {
    build(args);
  } else {
    console.error("usage: release_manifest.mjs <keygen|build> [options]");
    process.exit(2);
  }
} catch (error) {
  console.error(`release_manifest: ${error.message}`);
  process.exit(1);
}
