// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

// The linking page (decision 008). It runs in the browser, makes a secret that
// only it and Flim know, and shows two codes: one for Flim to scan, and then
// the one Signal scans. The helper, which holds Signal's connection, never
// sees the secret or Flim's key.

import qrcode from "./qr.mjs";

const page = document.getElementById("page");
const helper = page.dataset.helper.replace(/\/$/, "");
const steps = ["loading", "pair", "signal", "done", "failed"];

/** A short break in the connection is not the end of a link. */
const MOST_FAILURES = 5;

function show(step) {
  for (const name of steps) {
    document.getElementById(`step-${name}`).hidden = name !== step;
  }
}

export function base64url(bytes) {
  let text = "";
  for (const byte of bytes) text += String.fromCharCode(byte);
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function fromBase64url(text) {
  const padded = text.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((text.length + 3) % 4);
  return Uint8Array.from(atob(padded), (c) => c.charCodeAt(0));
}

function uuidBytes(uuid) {
  const hex = uuid.replace(/-/g, "");
  return Uint8Array.from({ length: 16 }, (_, i) => parseInt(hex.slice(2 * i, 2 * i + 2), 16));
}

/** Opens what Flim sealed with the secret: nonce, then the encrypted key and its tag. */
export async function openKey(sealed, secret, session) {
  const bytes = fromBase64url(sealed);
  const key = await crypto.subtle.importKey("raw", secret, "AES-GCM", false, ["decrypt"]);
  const opened = await crypto.subtle.decrypt(
    { name: "AES-GCM", iv: bytes.slice(0, 12), additionalData: uuidBytes(session) },
    key,
    bytes.slice(12),
  );
  return new Uint8Array(opened);
}

/** The text of the code that Signal scans, as the core writes it. */
export function signalUrl(address, publicKey) {
  let text = "";
  for (const byte of publicKey) text += String.fromCharCode(byte);
  return `sgnl://linkdevice?uuid=${encodeURIComponent(address)}&pub_key=${encodeURIComponent(btoa(text))}`;
}

function draw(element, text) {
  const code = qrcode(0, "M");
  code.addData(text);
  code.make();
  const svg = new DOMParser().parseFromString(code.createSvgTag({ scalable: true, margin: 0 }), "image/svg+xml");
  element.replaceChildren(document.importNode(svg.documentElement, true));
  element.dataset.text = text;
}

async function ask(path, token) {
  const response = await fetch(`${helper}/v1/sessions${path}`, {
    method: path === "" ? "POST" : "GET",
    headers: token ? { authorization: `Bearer ${token}` } : {},
    cache: "no-store",
    credentials: "omit",
    referrerPolicy: "no-referrer",
  });
  if (!response.ok) throw new Error(String(response.status));
  return response.json();
}

async function run() {
  show("loading");
  const secret = crypto.getRandomValues(new Uint8Array(32));
  const { session, page_token: token } = await ask("", null);
  draw(document.getElementById("pairing-code"), `flim-link:${session}:${base64url(secret)}`);
  show("pair");

  let failures = 0;
  let publicKey = null;
  for (;;) {
    await new Promise((resolve) => setTimeout(resolve, 1000));
    let status;
    try {
      status = await ask(`/${session}/status`, token);
    } catch (error) {
      // A session that has ended is 404. Anything else may pass.
      failures += 1;
      if (error.message === "404" || failures > MOST_FAILURES) throw error;
      continue;
    }
    failures = 0;
    if (status.state === "done") return show("done");
    if (status.key && !publicKey) publicKey = await openKey(status.key, secret, session);
    if (publicKey && status.address) {
      const text = signalUrl(status.address, publicKey);
      const code = document.getElementById("signal-code");
      if (code.dataset.text !== text) draw(code, text);
      show("signal");
    }
  }
}

function start() {
  run().catch(() => show("failed"));
}

document.getElementById("start-again").addEventListener("click", start);
start();
