#!/usr/bin/env node
// Fleet Node capacity benchmark (no external deps). Starts the real fleet-node
// binary with a temporary SQLite DB, simulates couriers with ES256 credentials
// and DPoP, and measures registration, roster, live snapshot, burst location
// ingestion and saturation throughput.
import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { spawn, execFileSync } from 'node:child_process';
import { performance } from 'node:perf_hooks';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const args = Object.fromEntries(process.argv.slice(2).map((a, i, arr) => a.startsWith('--') ? [a.slice(2), arr[i + 1] && !arr[i + 1].startsWith('--') ? arr[i + 1] : 'true'] : null).filter(Boolean));
const BIN = args.bin || path.resolve(__dirname, '..', 'target', 'release', 'fleet-node.exe');
const TARGETS = (args.couriers || '100,500,1000').split(',').map(Number);
const BURST_ROUNDS = Number(args.rounds || 3);
const SAT_CONCURRENCY = Number(args.concurrency || 64);
const SAT_SECONDS = Number(args.seconds || 5);
const REGISTER_CONCURRENCY = Number(args.registerConcurrency || 24);
const OUT = args.out || path.join(os.tmpdir(), `fleet-bench-${Date.now()}.json`);
const AGENCY = 'agency-bench';
const NODE = 'node-bench';
const ISSUER = 'https://identity.bench.test';
const ADMIN_TOKEN = 'bench-admin-token';
const SKEW = 0;

const b64u = (buf) => Buffer.from(buf).toString('base64url');
const nowSecs = () => Math.floor(Date.now() / 1000);

function makeKey(kid) {
  const { publicKey, privateKey } = crypto.generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
  const jwk = publicKey.export({ format: 'jwk' });
  const pub = { kty: jwk.kty, crv: jwk.crv, x: jwk.x, y: jwk.y, alg: 'ES256', use: 'sig' };
  if (kid) pub.kid = kid;
  const thumbInput = JSON.stringify({ crv: jwk.crv, kty: jwk.kty, x: jwk.x, y: jwk.y });
  const jkt = b64u(crypto.createHash('sha256').update(thumbInput).digest());
  return { privateKey, publicKey, pub, jwkPub: { kty: jwk.kty, crv: jwk.crv, x: jwk.x, y: jwk.y }, jkt };
}
function signJws(header, payload, privateKey) {
  const input = `${b64u(JSON.stringify(header))}.${b64u(JSON.stringify(payload))}`;
  const sig = crypto.sign('sha256', Buffer.from(input), { key: privateKey, dsaEncoding: 'ieee-p1363' });
  return `${input}.${b64u(sig)}`;
}
function dpopProof(key, method, htu, token, iat = nowSecs()) {
  const header = { typ: 'dpop+jwt', alg: 'ES256', jwk: key.jwkPub };
  const payload = { jti: crypto.randomUUID(), htm: method, htu, iat };
  if (token) payload.ath = b64u(crypto.createHash('sha256').update(token).digest());
  return signJws(header, payload, key.privateKey);
}
function credential(issuerKey, key, sub, scope) {
  const iat = nowSecs();
  const claims = {
    iss: ISSUER,
    aud: `fleet:${AGENCY}:${NODE}`,
    sub,
    typ: 'fleet-courier-v1',
    nbf: iat,
    iat,
    exp: iat + 900,
    jti: crypto.randomUUID(),
    agency_id: AGENCY,
    node_id: NODE,
    verification: 'VERIFIED',
    verification_epoch: 1,
    scope,
    cnf: { jkt: key.jkt },
  };
  return signJws({ alg: 'ES256', typ: 'fleet-courier-v1', kid: 'bench-issuer-1' }, claims, issuerKey.privateKey);
}
function percentile(sorted, p) {
  if (!sorted.length) return 0;
  const idx = Math.min(sorted.length - 1, Math.ceil((p / 100) * sorted.length) - 1);
  return sorted[Math.max(0, idx)];
}
function stats(samples) {
  const s = [...samples].sort((a, b) => a - b);
  const sum = s.reduce((a, b) => a + b, 0);
  return {
    count: s.length,
    avg_ms: +(sum / Math.max(1, s.length)).toFixed(2),
    p50_ms: +percentile(s, 50).toFixed(2),
    p90_ms: +percentile(s, 90).toFixed(2),
    p95_ms: +percentile(s, 95).toFixed(2),
    p99_ms: +percentile(s, 99).toFixed(2),
    max_ms: +(s[s.length - 1] || 0).toFixed(2),
  };
}
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
function rssMb(pid) {
  try {
    const csv = execFileSync('tasklist', ['/FI', `PID eq ${pid}`, '/FO', 'CSV', '/NH'], { encoding: 'utf8' }).trim();
    const cols = csv.split('","').map((c) => c.replace(/^"|"$/g, ''));
    const mem = cols[4]?.replace(/[^0-9]/g, '');
    return mem ? +(Number(mem) / 1024).toFixed(1) : null;
  } catch { return null; }
}

async function main() {
  const port = 19000 + Math.floor(Math.random() * 2000);
  const base = `http://127.0.0.1:${port}`;
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'lumon-fleet-bench-'));
  const dbPath = path.join(dir, 'fleet-bench.sqlite3');
  const issuer = makeKey('bench-issuer-1');
  const jwks = JSON.stringify({ keys: [issuer.pub] });
  const env = {
    ...process.env,
    FLEET_BIND_ADDR: `127.0.0.1:${port}`,
    FLEET_DB_PATH: dbPath,
    FLEET_NODE_ID: NODE,
    FLEET_AGENCY_ID: AGENCY,
    FLEET_ADMIN_TOKEN: ADMIN_TOKEN,
    FLEET_ISSUER: ISSUER,
    FLEET_ISSUER_JWK: jwks,
    FLEET_PUBLIC_URL: base,
    FLEET_TRANSPORT: 'direct',
    FLEET_HEARTBEAT_SECS: '1',
  };
  const child = spawn(BIN, [], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let stderr = '';
  child.stderr.on('data', (d) => { stderr += d; });
  child.stdout.on('data', () => {});
  const cleanup = () => { try { child.kill(); } catch {} };
  process.on('exit', cleanup);

  for (let i = 0; i < 100; i++) {
    try {
      const r = await fetch(`${base}/healthz`, { signal: AbortSignal.timeout(500) });
      if (r.ok) break;
    } catch {}
    if (i === 99) throw new Error(`fleet-node did not become healthy: ${stderr}`);
    await sleep(100);
  }

  const admin = async (method, p, body) => {
    const res = await fetch(`${base}${p}`, {
      method,
      headers: { authorization: `Bearer ${ADMIN_TOKEN}`, ...(body ? { 'content-type': 'application/json' } : {}) },
      body: body ? JSON.stringify(body) : undefined,
      signal: AbortSignal.timeout(60_000),
    });
    const text = await res.text();
    if (!res.ok) throw new Error(`${method} ${p} -> ${res.status}: ${text.slice(0, 300)}`);
    return { res, text, json: text ? JSON.parse(text) : null };
  };
  const courierReq = async (c, method, p, body, token = c.sessionToken, tokenForAth = c.sessionToken) => {
    const t0 = performance.now();
    const proof = dpopProof(c.key, method, `${base}${p}`, tokenForAth);
    const headers = { authorization: `DPoP ${token}`, dpop: proof };
    if (body) headers['content-type'] = 'application/json';
    const res = await fetch(`${base}${p}`, { method, headers, body: body ? JSON.stringify(body) : undefined, signal: AbortSignal.timeout(60_000) });
    const text = await res.text();
    const ms = performance.now() - t0;
    if (!res.ok) throw new Error(`${method} ${p} -> ${res.status}: ${text.slice(0, 300)}`);
    return { ms, json: text ? JSON.parse(text) : null };
  };

  async function registerOne(i) {
    const key = makeKey(null);
    const sub = `sub-bench-${i}-${crypto.randomUUID()}`;
    const invite = (await admin('POST', '/fleet/v1/admin/invites', {})).json;
    const joinCred = credential(issuer, key, sub, 'fleet:join fleet:session');
    await courierReq({ key }, 'POST', '/fleet/v1/join', { inviteToken: invite.token }, joinCred, joinCred);
    const sessionCred = credential(issuer, key, sub, 'fleet:join fleet:session');
    const session = (await courierReq({ key }, 'POST', '/fleet/v1/session', {}, sessionCred, sessionCred)).json;
    const c = { key, sub, sessionToken: session.sessionToken, shiftId: '', seq: 0, nextObserved: Date.now() };
    const shift = (await courierReq(c, 'POST', '/fleet/v1/shifts', {})).json;
    c.shiftId = shift.shift.id;
    return c;
  }
  async function registerRange(from, to) {
    const out = new Array(to - from);
    let next = from;
    const workers = Array.from({ length: Math.min(REGISTER_CONCURRENCY, to - from) }, async () => {
      while (true) {
        const i = next++;
        if (i >= to) return;
        out[i - from] = await registerOne(i);
      }
    });
    await Promise.all(workers);
    return out;
  }
  function locationBatch(c) {
    c.seq += 1;
    let observed = Date.now();
    if (observed < c.nextObserved) observed = c.nextObserved;
    c.nextObserved = observed;
    return {
      batchId: crypto.randomUUID(),
      shiftId: c.shiftId,
      events: [{ eventId: crypto.randomUUID(), seq: c.seq, observedAt: observed, lat: 9.93 + (c.seq % 100) * 0.00001, lng: -84.08, accuracyMeters: 12.5 }],
    };
  }
  async function sendLocation(c) {
    const batch = locationBatch(c);
    const t0 = performance.now();
    const proof = dpopProof(c.key, 'POST', `${base}/fleet/v1/locations/batch`, c.sessionToken);
    const res = await fetch(`${base}/fleet/v1/locations/batch`, {
      method: 'POST',
      headers: { authorization: `DPoP ${c.sessionToken}`, dpop: proof, 'content-type': 'application/json' },
      body: JSON.stringify(batch),
      signal: AbortSignal.timeout(60_000),
    });
    const text = await res.text();
    const ms = performance.now() - t0;
    if (!res.ok) throw Object.assign(new Error(`location ${res.status}: ${text.slice(0, 200)}`), { status: res.status });
    return ms;
  }

  async function openLive(timeoutMs = 10_000) {
    return new Promise((resolve, reject) => {
      const key = crypto.randomBytes(16).toString('base64');
      const started = performance.now();
      const sock = net.connect(port, '127.0.0.1');
      let buffer = Buffer.alloc(0);
      let handshaken = false;
      let headerBytes = 0;
      let snapshotMs = null;
      let snapshotBytes = 0;
      let frames = [];
      let waiters = [];
      const fail = (e) => { try { sock.destroy(); } catch {} reject(e); };
      const timer = setTimeout(() => fail(new Error('live handshake/snapshot timeout')), timeoutMs);
      const dispatch = (msg) => {
        if (waiters.length) waiters.shift()(msg); else frames.push(msg);
      };
      const parseFrames = () => {
        while (true) {
          if (buffer.length < 2) return;
          const b0 = buffer[0], b1 = buffer[1];
          const opcode = b0 & 0x0f;
          let len = b1 & 0x7f;
          let off = 2;
          if (len === 126) { if (buffer.length < 4) return; len = buffer.readUInt16BE(2); off = 4; }
          else if (len === 127) { if (buffer.length < 10) return; len = Number(buffer.readBigUInt64BE(2)); off = 10; }
          const masked = (b1 & 0x80) !== 0;
          if (masked) return fail(new Error('unexpected masked server frame'));
          if (buffer.length < off + len) return;
          const data = buffer.subarray(off, off + len);
          buffer = buffer.subarray(off + len);
          if (opcode === 0x8) { sock.end(); return; }
          if (opcode === 0x9) { /* ping */ continue; }
          if (opcode === 0x1) {
            const text = data.toString('utf8');
            if (snapshotMs === null) {
              snapshotBytes = len;
              snapshotMs = +(performance.now() - started).toFixed(2);
              clearTimeout(timer);
              resolve({
                snapshotMs, snapshotBytes, snapshot: JSON.parse(text),
                next: (ms = 3000) => new Promise((res, rej) => {
                  if (frames.length) return res(frames.shift());
                  const to = setTimeout(() => rej(new Error('live frame timeout')), ms);
                  waiters.push((msg) => { clearTimeout(to); res(msg); });
                }),
                close: () => { try { sock.destroy(); } catch {} },
                totalBytes: () => headerBytes,
              });
            } else {
              dispatch(JSON.parse(text));
            }
          }
        }
      };
      sock.on('error', fail);
      sock.on('connect', () => {
        sock.write(
          `GET /fleet/v1/admin/live HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: ${key}\r\nSec-WebSocket-Version: 13\r\nAuthorization: Bearer ${ADMIN_TOKEN}\r\n\r\n`
        );
      });
      sock.on('data', (chunk) => {
        buffer = Buffer.concat([buffer, chunk]);
        if (!handshaken) {
          const idx = buffer.indexOf('\r\n\r\n');
          if (idx === -1) return;
          const head = buffer.subarray(0, idx).toString('latin1');
          if (!/^HTTP\/1\.1 101/i.test(head)) return fail(new Error(`ws handshake failed: ${head.slice(0, 200)}`));
          headerBytes = idx + 4;
          buffer = buffer.subarray(idx + 4);
          handshaken = true;
        }
        parseFrames();
      });
    });
  }

  const results = {
    startedAt: new Date().toISOString(),
    binary: BIN,
    binarySha256: crypto.createHash('sha256').update(fs.readFileSync(BIN)).digest('hex'),
    host: { platform: process.platform, cpus: os.cpus().length, cpu: os.cpus()[0]?.model, mem_gb: +(os.totalmem() / 1024 ** 3).toFixed(1) },
    scenarios: [],
    errors: [],
  };
  const couriers = [];
  for (const target of TARGETS) {
    const t0 = performance.now();
    const added = await registerRange(couriers.length, target);
    couriers.push(...added);
    const registerMs = performance.now() - t0;
    console.log(`[N=${target}] registered ${added.length} in ${(registerMs / 1000).toFixed(1)}s`);

    // Roster latency + bytes.
    const rosterTimes = [], rosterSizes = [];
    let rosterCount = 0;
    for (let i = 0; i < 3; i++) {
      const t = performance.now();
      const r = await admin('GET', '/fleet/v1/admin/couriers');
      rosterTimes.push(performance.now() - t);
      rosterSizes.push(Buffer.byteLength(r.text));
      rosterCount = r.json.couriers.length;
    }
    // Live snapshot.
    const live = await openLive();
    const snapshotAttempts = [live.snapshotMs];
    const snapshotBytes = live.snapshotBytes;
    live.close();
    // API metrics.
    const metrics = (await admin('GET', '/fleet/v1/admin/metrics')).json;
    const dbBytes = fs.existsSync(dbPath) ? fs.statSync(dbPath).size : 0;
    const walBytes = fs.existsSync(`${dbPath}-wal`) ? fs.statSync(`${dbPath}-wal`).size : 0;
    const mem = rssMb(child.pid);

    // Burst: every courier sends one location batch per round (5s cadence is N/5 rps).
    const burstSamples = [];
    let burstErrors = 0;
    const burstStart = performance.now();
    for (let r = 0; r < BURST_ROUNDS; r++) {
      const settled = await Promise.allSettled(couriers.map((c) => sendLocation(c)));
      for (const s of settled) { if (s.status === 'fulfilled') burstSamples.push(s.value); else burstErrors++; }
    }
    const burstWall = (performance.now() - burstStart) / 1000;
    console.log(`[N=${target}] burst ${burstSamples.length} req in ${burstWall.toFixed(2)}s (${(burstSamples.length / burstWall).toFixed(0)} req/s), errors=${burstErrors}`);

    // Saturation closed-loop for SAT_SECONDS.
    const satSamples = [];
    let satErrors = 0;
    const satStart = performance.now();
    const deadline = satStart + SAT_SECONDS * 1000;
    // Capture sample counts; windows timestamps not needed for rate.
    await Promise.all(Array.from({ length: SAT_CONCURRENCY }, async (_, w) => {
      let i = w;
      while (performance.now() < deadline) {
        const c = couriers[i++ % couriers.length];
        try { satSamples.push(await sendLocation(c)); } catch { satErrors++; }
      }
    }));
    const satWall = (performance.now() - satStart) / 1000;
    const satRate = satSamples.length / satWall;
    console.log(`[N=${target}] saturation ${satSamples.length} req in ${satWall.toFixed(2)}s (${satRate.toFixed(0)} req/s), p95=${stats(satSamples).p95_ms}ms errors=${satErrors}`);

    // Live delta latency: 10 sequential location events to the WS snapshot subscriber.
    const deltaSamples = [];
    const live2 = await openLive();
    for (let i = 0; i < 10; i++) {
      const c = couriers[i % couriers.length];
      const t = performance.now();
      await sendLocation(c);
      while (true) {
        const msg = await live2.next(3000);
        if (msg.type === 'delta') { deltaSamples.push(performance.now() - t); break; }
      }
    }
    live2.close();

    const scenario = {
      couriers: target,
      registered_total: couriers.length,
      register_ms: +registerMs.toFixed(1),
      roster_count: rosterCount,
      roster_ms: stats(rosterTimes),
      roster_bytes: rosterSizes[rosterSizes.length - 1],
      live_snapshot_ms: snapshotAttempts,
      live_snapshot_bytes: snapshotBytes,
      delta_ms: stats(deltaSamples),
      db_bytes: dbBytes,
      wal_bytes: walBytes,
      rss_mb: mem,
      metrics,
      burst: { rounds: BURST_ROUNDS, requests: burstSamples.length, errors: burstErrors, wall_s: +burstWall.toFixed(2), req_per_s: +(burstSamples.length / burstWall).toFixed(1), latency: stats(burstSamples) },
      saturation: { concurrency: SAT_CONCURRENCY, requests: satSamples.length, errors: satErrors, wall_s: +satWall.toFixed(2), req_per_s: +satRate.toFixed(1), latency: stats(satSamples) },
    };
    results.scenarios.push(scenario);
    fs.writeFileSync(OUT, JSON.stringify(results, null, 2));
    console.log(`[N=${target}] roster ${rosterTimes[0].toFixed(1)}ms ${scenario.roster_bytes}B | snapshot ${scenario.live_snapshot_ms}ms ${snapshotBytes}B | delta p95 ${scenario.delta_ms.p95_ms}ms | RSS ${mem}MB | DB ${(dbBytes / 1024).toFixed(0)}KB`);
  }
  results.finishedAt = new Date().toISOString();
  fs.writeFileSync(OUT, JSON.stringify(results, null, 2));
  cleanup();
  console.log(`WROTE ${OUT}`);
}
main().catch((e) => { console.error(e); process.exit(1); });
