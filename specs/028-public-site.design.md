---
decision: 028
slug: public-site
created: 2026-12-13
---

# 028 — Public site (design)

Companion to [`028-public-site.md`](028-public-site.md). **Replay-canonical** with that decision.

## Context

The site already exists in `website/`. The linking page's behaviour is decision 008.

## Product design

| Page | Content |
|---|---|
| `/` | What Flim is, with an example chat |
| `/about` | Who makes it and why |
| `/help` | Short answers: linking, notifications, missing features, transcription, unlinking |
| `/privacy` | Privacy policy for the app, the relay, the link helper and the site |
| `/acceptable-use` | Terms of use |
| `/copyright` | Ownership and credits, including Signal's trademarks |
| `/source` | Where the code is |
| `/apps/ios` | How to get the iPhone app |
| `/apps/android` | How to get the Android app, once there is one (decision 031) |
| `/testers/ios` | How an iPhone tester finds their device identifier (decision 004). Not linked from anywhere. |
| `/link` | Linking page (decision 008). A static page whose script talks to the link helper. |
| `/summaries/`, `/summaries/terms`, `/summaries/privacy` | Flim's transcription service (decision 027) |
| `/versions.json` | Newest and oldest working versions (decision 003) |

- **The site has no backend.** Every page is a file. The script on `/link` runs in the user's browser and connects to the link helper at `link.flim.me`, which is a separate server (decisions 007, 008). The web host only delivers the page and sees nothing of the linking.
- `/versions.json` is a file too, updated with each release.
- `/link` and `/versions.json` are added together with decisions 008 and 003.
- `/testers/ios` is shared by hand with the people who need it. No page links to it, and search engines are asked not to list it. It holds only instructions, nothing secret.
- Addresses that the app links to do not change.
- Every page says in its footer: "Flim is independent and is not affiliated with Signal."
- The privacy page lists, for each server, what it sees, what it keeps and for how long.
- Written in English, in plain words. Contact: `hello@flim.me`.

## Platform notes

- Eleventy in `website/`, deployed to [statichost.eu](https://www.statichost.eu/) through `statichost.yml`. DNS is set by hand.
- Security headers are set for the whole site, with a stricter content security policy for `/link`.
- Whoever can change `/link` could show a code that links their own device to someone's Signal account. The web host, the domain and DNS, and the repository therefore need two-step sign-in, and as few people as possible with access.

## Open issues

_(none)_

## History

- 2026-12-13: first write
- 2026-12-13: identifier instructions moved from `/apps/ios` to an unlinked page; added `/apps/android`
- 2026-12-13: said that the site has no backend and how `/link` reaches the link helper; added sign-in protection
