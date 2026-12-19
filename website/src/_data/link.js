// Copyright 2026 Panu Hällfors
// SPDX-License-Identifier: AGPL-3.0-only

// Where the link helper is (decision 008). A build can point the page at
// another helper, for testing, with HELPER_URL.
const helper = process.env.HELPER_URL || "https://link.flim.me";

module.exports = {
  helper,
  // Nothing from anywhere else: no third-party scripts, and connections only
  // to the helper (decision 028).
  csp: [
    "default-src 'none'",
    "script-src 'self'",
    "style-src 'self'",
    "img-src 'self' data:",
    `connect-src ${helper}`,
    "base-uri 'none'",
    "form-action 'none'",
  ].join("; "),
};
