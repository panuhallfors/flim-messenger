// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

// Decisions 028 and 003: every page that the site promises exists after a
// build, no page links to the testers' page, and the version file has the
// form that the core reads.

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const site = join(root, "_site");

execFileSync("npx", ["@11ty/eleventy", "--quiet"], { cwd: root });

function files(folder) {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    return statSync(path).isDirectory() ? files(path) : [path];
  });
}

const pages = [
  "", "about", "help", "privacy", "acceptable-use", "copyright", "source",
  "apps/ios", "apps/android", "testers/ios", "link",
  "summaries", "summaries/terms", "summaries/privacy",
];

test("d028_every_page_of_the_site_exists", () => {
  for (const page of pages) {
    assert.ok(existsSync(join(site, page, "index.html")), `/${page}`);
  }
  assert.ok(existsSync(join(site, "versions.json")));
});

test("d028_every_address_that_pages_link_to_on_the_site_exists", () => {
  for (const file of files(site).filter((f) => f.endsWith(".html"))) {
    const html = readFileSync(file, "utf8");
    for (const [, href] of html.matchAll(/href="(\/[^"#?]*)/g)) {
      const clean = href.replace(/\/$/, "");
      const found =
        existsSync(join(site, clean, "index.html")) ||
        existsSync(join(site, clean));
      assert.ok(found, `${file} links to ${href}`);
    }
  }
});

test("d004_no_page_links_to_the_testers_page_and_it_asks_not_to_be_listed", () => {
  for (const file of files(site).filter((f) => f.endsWith(".html"))) {
    if (file.includes("/testers/")) continue;
    assert.ok(!readFileSync(file, "utf8").includes("/testers/"), file);
  }
  const testers = readFileSync(join(site, "testers/ios/index.html"), "utf8");
  assert.match(testers, /noindex/);
  assert.match(readFileSync(join(site, "robots.txt"), "utf8"), /Disallow: \/testers\//);
});

test("d003_the_version_file_names_the_newest_and_oldest_working_version", () => {
  const versions = JSON.parse(readFileSync(join(site, "versions.json"), "utf8"));
  for (const [platform, { newest, oldest }] of Object.entries(versions)) {
    const number = /^\d+\.\d+\.\d+$/;
    assert.match(newest, number, platform);
    assert.match(oldest, number, platform);
  }
});

test("d028_no_page_loads_anything_from_another_site_or_sets_a_cookie", () => {
  for (const file of files(site).filter((f) => f.endsWith(".html"))) {
    const html = readFileSync(file, "utf8");
    assert.ok(!/(src|href)="https?:\/\/(?!flim\.me)[^"]*"[^>]*rel="(stylesheet|preload)"/.test(html), file);
    assert.ok(!/<(script|img|iframe|link)[^>]+(src|href)="https?:\/\//.test(html.replace(/<a [^>]*>/g, "")), file);
    assert.ok(!/document\.cookie/.test(html), file);
  }
});
