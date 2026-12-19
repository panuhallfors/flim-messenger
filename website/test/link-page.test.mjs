// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

// Decision 008: the /link page, in Chromium, against the real link helper and
// a stand-in for Signal's linking connection. A script plays Flim.
//
//   cargo build --manifest-path ../servers/link-helper/Cargo.toml
//   npm test            (needs Chromium: CHROMIUM=/usr/bin/chromium)

import { spawn, execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync, createReadStream, existsSync, statSync } from "node:fs";
import { createServer as httpServer } from "node:http";
import { createServer as httpsServer } from "node:https";
import { tmpdir } from "node:os";
import { join, extname, resolve } from "node:path";
import { webcrypto as crypto } from "node:crypto";
import assert from "node:assert/strict";
import test from "node:test";
import puppeteer from "puppeteer-core";
import { WebSocketServer } from "ws";

const here = resolve(import.meta.dirname);
const helperBinary = process.env.LINK_HELPER || join(process.env.CARGO_TARGET_DIR || resolve(here, "../../servers/link-helper/target"), "debug/link-helper");
const chromium = process.env.CHROMIUM || "/usr/bin/chromium";

const free = () =>
  new Promise((done) => {
    const probe = httpServer().listen(0, "127.0.0.1", () => {
      const { port } = probe.address();
      probe.close(() => done(port));
    });
  });

// Protobuf by hand: the little of Signal's websocket messages that the helper reads.
const varint = (n) => {
  const out = [];
  while (n > 127) { out.push((n & 127) | 128); n = Math.floor(n / 128); }
  out.push(n);
  return Buffer.from(out);
};
const field = (tag, bytes) => Buffer.concat([varint((tag << 3) | 2), varint(bytes.length), bytes]);
const number = (tag, n) => Buffer.concat([varint(tag << 3), varint(n)]);
const request = (path, body, id) =>
  Buffer.concat([number(1, 1), field(2, Buffer.concat([field(1, Buffer.from("PUT")), field(2, Buffer.from(path)), field(3, body), number(4, id)]))]);

/** Signal's linking connection, as far as the helper uses it. */
async function standInSignal(directory) {
  execFileSync("openssl", ["req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes", "-days", "2",
    "-keyout", join(directory, "key.pem"), "-out", join(directory, "cert.pem"), "-subj", "/CN=stand-in",
    "-addext", "subjectAltName=IP:127.0.0.1", "-addext", "basicConstraints=critical,CA:FALSE"], { stdio: "ignore" });
  const server = httpsServer({ key: readFileSync(join(directory, "key.pem")), cert: readFileSync(join(directory, "cert.pem")) });
  const sockets = new WebSocketServer({ server });
  let count = 0;
  const open = [];
  sockets.on("connection", (socket) => {
    count += 1;
    open.push(socket);
    const address = Buffer.from(`address-${count}`);
    socket.send(request("/v1/address", field(1, address), count));
    socket.on("message", () => {});
  });
  const port = await free();
  await new Promise((done) => server.listen(port, "127.0.0.1", done));
  return {
    port,
    url: `wss://127.0.0.1:${port}/`,
    root: join(directory, "cert.pem"),
    connections: () => count,
    reply: (bytes) => open.at(-1).send(request("/v1/message", bytes, 1000)),
    close: () => { sockets.close(); server.close(); server.closeAllConnections?.(); },
  };
}

function staticSite(directory) {
  const types = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".png": "image/png" };
  return httpServer((req, res) => {
    let path = join(directory, decodeURIComponent(new URL(req.url, "http://x").pathname));
    if (existsSync(path) && statSync(path).isDirectory()) path = join(path, "index.html");
    if (!path.startsWith(directory) || !existsSync(path)) { res.writeHead(404).end(); return; }
    res.writeHead(200, { "content-type": types[extname(path)] || "application/octet-stream" });
    createReadStream(path).pipe(res);
  });
}

const base64url = (bytes) => Buffer.from(bytes).toString("base64url");

/** Flim's side: seals a key for the page, as the core does. */
async function seal(secret, session, plaintext) {
  const key = await crypto.subtle.importKey("raw", secret, "AES-GCM", false, ["encrypt"]);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const aad = Buffer.from(session.replace(/-/g, ""), "hex");
  const sealed = new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv, additionalData: aad }, key, plaintext));
  return base64url(Buffer.concat([iv, sealed]));
}

async function setup(t) {
  const directory = mkdtempSync(join(tmpdir(), "link-page-"));
  const signal = await standInSignal(directory);
  const helperPort = await free();
  const sitePort = await free();
  const site = join(directory, "site");
  execFileSync("npx", ["@11ty/eleventy", `--output=${site}`], {
    cwd: resolve(here, ".."),
    env: { ...process.env, HELPER_URL: `http://127.0.0.1:${helperPort}` },
    stdio: "ignore",
  });
  const server = staticSite(site);
  await new Promise((done) => server.listen(sitePort, "127.0.0.1", done));
  const helper = spawn(helperBinary, [], {
    env: {
      ...process.env,
      LISTEN: `127.0.0.1:${helperPort}`,
      SIGNAL_URL: signal.url,
      SIGNAL_EXTRA_ROOT_FILE: signal.root,
      ALLOW_ORIGIN: `http://127.0.0.1:${sitePort}`,
    },
    stdio: "ignore",
  });
  for (let i = 0; i < 100; i++) {
    try { await fetch(`http://127.0.0.1:${helperPort}/v1/sessions/x/status`); break; } catch { await new Promise((r) => setTimeout(r, 50)); }
  }
  const browser = await puppeteer.launch({ executablePath: chromium, args: ["--no-sandbox"], headless: true });
  t.after(async () => {
    await browser.close();
    helper.kill();
    server.close();
    signal.close();
  });
  return { signal, helper, helperUrl: `http://127.0.0.1:${helperPort}`, pageUrl: `http://127.0.0.1:${sitePort}/link/`, browser, sitePort, helperPort };
}

const text = (page, selector) => page.$eval(selector, (element) => element.dataset.text);

test("d008 the page walks through pairing, the Signal code and done, and nothing leaves but to the helper", async (t) => {
  const s = await setup(t);
  const page = await s.browser.newPage();
  const requests = [];
  page.on("request", (request) => requests.push(request.url()));
  await page.evaluateOnNewDocument(() => {
    document.addEventListener("securitypolicyviolation", (e) => (globalThis.__violations ??= []).push(e.blockedURI));
  });
  await page.goto(s.pageUrl);

  // The pairing code, with the warning.
  await page.waitForFunction(() => document.getElementById("pairing-code")?.dataset.text);
  assert.match(await page.$eval("#warning", (e) => e.textContent), /Only continue if you started this in\s+Flim on your own phone/);
  const pairing = await text(page, "#pairing-code");
  const [, session, secretText] = pairing.match(/^flim-link:([0-9a-f-]{36}):([A-Za-z0-9_-]{43})$/);
  const secret = Buffer.from(secretText, "base64url");
  assert.equal(secret.length, 32);
  assert.equal(await page.$eval("#step-pair", (e) => e.hidden), false);
  assert.equal(await page.$eval("#step-signal", (e) => e.hidden), true);
  assert.equal(await page.$eval("#pairing-code svg", (e) => e.tagName), "svg");

  // Flim scans it and gives its key, sealed. The helper only holds a sealed box.
  const publicKey = Uint8Array.from([5, ...Array.from({ length: 32 }, (_, i) => i + 100)]);
  const pickup = base64url(crypto.getRandomValues(new Uint8Array(32)));
  const sealed = await seal(secret, session, publicKey);
  const given = await fetch(`${s.helperUrl}/v1/sessions/${session}/key`, {
    method: "PUT", headers: { "content-type": "application/json" }, body: JSON.stringify({ key: sealed, pickup_token: pickup }),
  });
  assert.equal(given.status, 204);

  // The page shows the code Signal scans, built from the address and Flim's key.
  await page.waitForFunction(() => document.getElementById("signal-code")?.dataset.text);
  const code = new URL((await text(page, "#signal-code")).replace("sgnl://", "http://"));
  assert.match(code.searchParams.get("uuid"), /^address-\d+$/);
  assert.deepEqual(Buffer.from(code.searchParams.get("pub_key"), "base64"), Buffer.from(publicKey));
  assert.equal(await page.$eval("#step-signal", (e) => e.hidden), false);
  assert.equal(await page.$eval("#step-pair", (e) => e.hidden), true);

  // Signal answers; Flim picks the reply up from the helper, once.
  s.signal.reply(Buffer.from([1, 2, 3, 4]));
  await page.waitForFunction(() => !document.getElementById("step-done").hidden, { timeout: 10000 });
  let reply;
  for (let i = 0; i < 20 && !reply; i++) {
    const response = await fetch(`${s.helperUrl}/v1/sessions/${session}/reply`, { headers: { authorization: `Bearer ${pickup}` } });
    if (response.status === 200) reply = Buffer.from(await response.arrayBuffer());
    else await new Promise((r) => setTimeout(r, 200));
  }
  assert.deepEqual(reply, Buffer.from([1, 2, 3, 4]));
  const again = await fetch(`${s.helperUrl}/v1/sessions/${session}/reply`, { headers: { authorization: `Bearer ${pickup}` } });
  assert.equal(again.status, 404);
  assert.match(await page.$eval("#step-done", (e) => e.textContent), /Go back to Flim/);

  // Only the site and the helper were asked; no cookies; the page cannot reach anyone else.
  for (const url of requests) {
    const { port } = new URL(url);
    assert.ok([String(s.sitePort), String(s.helperPort)].includes(port), url);
  }
  assert.equal(await page.evaluate(() => document.cookie), "");
  assert.equal((await page.cookies()).length, 0);
  const blocked = await page.evaluate(async () => {
    try { await fetch("http://127.0.0.1:9/elsewhere"); return false; } catch { return true; }
  });
  assert.equal(blocked, true);
  assert.ok((await page.evaluate(() => globalThis.__violations ?? [])).some((uri) => uri.includes("127.0.0.1:9")));
});

test("d008 when the helper is gone the page says so and offers to start again", async (t) => {
  const s = await setup(t);
  const page = await s.browser.newPage();
  await page.goto(s.pageUrl);
  await page.waitForFunction(() => document.getElementById("pairing-code")?.dataset.text);
  s.helper.kill();
  await page.waitForFunction(() => !document.getElementById("step-failed").hidden, { timeout: 10000 });
  assert.match(await page.$eval("#step-failed", (e) => e.textContent), /Start again/);
  assert.equal(await page.$eval("#step-pair", (e) => e.hidden), true);
});

test("d008 the page does not work with the secret of another session", async (t) => {
  const s = await setup(t);
  const page = await s.browser.newPage();
  await page.goto(s.pageUrl);
  await page.waitForFunction(() => document.getElementById("pairing-code")?.dataset.text);
  const [, session] = (await text(page, "#pairing-code")).match(/^flim-link:(.{36}):(.{43})$/);
  // A key sealed with some other secret cannot be opened, so no Signal code is shown.
  const sealed = await seal(crypto.getRandomValues(new Uint8Array(32)), session, Uint8Array.from([5, ...new Uint8Array(32)]));
  await fetch(`${s.helperUrl}/v1/sessions/${session}/key`, {
    method: "PUT", headers: { "content-type": "application/json" }, body: JSON.stringify({ key: sealed, pickup_token: "y".repeat(32) }),
  });
  await page.waitForFunction(() => !document.getElementById("step-failed").hidden, { timeout: 10000 });
  assert.equal(await page.$eval("#step-signal", (e) => e.hidden), true);
});
