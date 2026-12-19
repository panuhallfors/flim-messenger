---
id: 028
slug: public-site
title: Public site
kind: product
status:
  site: built
created: 2026-12-13
amends: []
---

# 028 — Public site

## Intent

`flim.me` explains what Flim is, tells honestly what it does with data, helps when something is unclear, and hosts the page used for linking.

## Acceptance

- [ ] A visitor understands what Flim is, that it needs a Signal account, and that it is independent of Signal.
- [ ] Every link in the app to help, policies and source code leads to a page that fits.
- [ ] The privacy page matches what the app and servers really do.
- [ ] The site uses no cookies, analytics or third-party content.

## Non-goals

- Hosting on Flim's own servers.
- A blog, newsletter or user accounts.
- Policies approved by a lawyer. They are honest drafts until then.

Design: [`028-public-site.design.md`](028-public-site.design.md)

## Verification

### site

- Tests (2026-12-20, pass), `website/test/pages.test.mjs`: `d028_every_page_of_the_site_exists`, `d028_every_address_that_pages_link_to_on_the_site_exists`, `d028_no_page_loads_anything_from_another_site_or_sets_a_cookie`, and the tests of `/link` (decision 008).
- Built: `/apps/android`, `/testers/ios`, `/versions.json` and a note on the privacy page about the hidden note that Flim adds to messages. The other pages were there before.
- Not checked: that the privacy page matches the app (the iOS app is not written), and the headers and certificates at the host.

## History

- 2026-12-13: proposed
- 2026-12-13: accepted
- 2026-12-20: site built
