# Decision index

Replay order is `id` ascending. Each id is the decision plus its `.design.md` when there is one. A later id wins on conflict. To write a new entry, see [DECISION-TEMPLATE.md](DECISION-TEMPLATE.md), [DESIGN-TEMPLATE.md](DESIGN-TEMPLATE.md), the top-level `AGENTS.md` and `/decision`.

Status is per component: `draft` | `accepted` | `implementing` | `built` | `done` | `withdrawn` | `deferred`. `—` means the component is not involved.

## Foundation

| id | slug | core | ios | android | server | site | intent | design |
|----|------|------|-----|---------|--------|------|--------|--------|
| 001 | [product-baseline](001-product-baseline.md) | — | — | — | — | — | Independent AGPL client for an existing Signal account, linked as an extra device; no analytics | — |
| 002 | [shared-core](002-shared-core.md) | built | implementing | deferred | — | — | One Rust core on libsignal-service-rs holds all non-UI logic; native apps stay thin; works within the iOS extension's memory limit | [design](002-shared-core.design.md) |
| 003 | [signal-compatibility](003-signal-compatibility.md) | built | built | deferred | — | built | Pinned versions, at least monthly updates, honest client name, and a clear "update required" state | [design](003-signal-compatibility.design.md) |
| 004 | [ios-ad-hoc-distribution](004-ios-ad-hoc-distribution.md) | — | built | — | — | built | Flim for iPhone is first given to registered testers as ad hoc builds | [design](004-ios-ad-hoc-distribution.design.md) |
| 005 | [app-identity](005-app-identity.md) | — | built | deferred | — | — | Named Flim, id me.flim, own icon and splash, English and Finnish | [design](005-app-identity.design.md) |
| 006 | [visual-language](006-visual-language.md) | — | built | deferred | — | — | Neutral surfaces, glass controls, one signature gradient; tokens, components and the index of reference boards | [design](006-visual-language.design.md) |
| 007 | [server-deployment](007-server-deployment.md) | — | — | — | built | — | One UpCloud Kubernetes cluster, deployed with OpenTofu, for the push relay and link helper, with no history kept | [design](007-server-deployment.design.md) |
| 034 | [own-sqlcipher-provider](034-own-sqlcipher-provider.md) | draft | — | — | — | — | Ask the author of the database crypto provider to state its licence, and write our own if they do not in time | [design](034-own-sqlcipher-provider.design.md) |

## Usable client

| id | slug | core | ios | android | server | site | intent | design |
|----|------|------|-----|---------|--------|------|--------|--------|
| 008 | [linking](008-linking.md) | implementing | built | deferred | built | built | Link by QR code; when Signal is on the same phone, flim.me/link shows the code with the help of a small server | [design](008-linking.design.md) |
| 009 | [local-data](009-local-data.md) | built | built | deferred | — | — | Encrypted local storage, disappearing messages, and what happens when Flim is unlinked | [design](009-local-data.design.md) |
| 010 | [chat-list](010-chat-list.md) | implementing | built | deferred | — | — | One list with no tab bar; search and new chat at the bottom, in thumb reach | [design](010-chat-list.design.md) |
| 011 | [thumb-reach-exit](011-thumb-reach-exit.md) | — | built | deferred | — | — | A chat opens from its row as a popup and closes with a full-width strip at the bottom; no back arrow | [design](011-thumb-reach-exit.design.md) |
| 012 | [conversations](012-conversations.md) | implementing | built | deferred | — | — | Text, replies, reactions, edits, deletions, links, receipts, typing and disappearing-message timers | [design](012-conversations.design.md) |
| 013 | [unsupported-messages](013-unsupported-messages.md) | built | built | deferred | — | — | Unknown or unsupported content gets one plain placeholder that points to Signal | [design](013-unsupported-messages.design.md) |
| 014 | [groups](014-groups.md) | built | built | deferred | — | — | Create, join, manage and leave Signal groups | [design](014-groups.design.md) |
| 015 | [trust-and-requests](015-trust-and-requests.md) | implementing | built | deferred | — | — | Unknown senders need approval; block, delete and verify people as in Signal | [design](015-trust-and-requests.design.md) |
| 016 | [media-and-files](016-media-and-files.md) | built | built | deferred | — | — | Photos, videos, files, contacts, locations and polls; camera next to the record button | [design](016-media-and-files.design.md) |
| 017 | [voice-messages](017-voice-messages.md) | built | built | deferred | — | — | Recording is the primary action in every chat; tap for hands-free, hold to talk | [design](017-voice-messages.design.md) |
| 018 | [calls-as-information](018-calls-as-information.md) | built | built | deferred | — | — | Calls appear as events, with a quiet banner while one rings; Flim never places or answers them | [design](018-calls-as-information.design.md) |
| 019 | [settings](019-settings.md) | built | built | deferred | — | — | One short page: transcription, appearance, reaction notifications, receipts, typing, link previews, blocked people; the rest stays in Signal | [design](019-settings.design.md) |

## Notifications

| id | slug | core | ios | android | server | site | intent | design |
|----|------|------|-----|---------|--------|------|--------|--------|
| 020 | [local-notifications](020-local-notifications.md) | implementing | built | deferred | — | — | Flim fetches when it is opened and when the OS allows, and shows its own notifications with sender and text | [design](020-local-notifications.design.md) |
| 021 | [hidden-flim-data](021-hidden-flim-data.md) | built | — | — | — | — | One hidden field in Signal messages carries Flim detection, doorbell tokens and voice briefs | [design](021-hidden-flim-data.design.md) |
| 022 | [doorbell](022-doorbell.md) | built | built | deferred | built | — | Flim senders ring the recipient through Flim's own relay, with empty pushes and no history | [design](022-doorbell.design.md) |

## Voice briefs

| id | slug | core | ios | android | server | site | intent | design |
|----|------|------|-----|---------|--------|------|--------|--------|
| 023 | [voice-brief](023-voice-brief.md) | built | built | deferred | — | — | Every voice message gets a title and summary, with the transcript a tap away; the sender's version is shared, hidden to Flim users and as a reply to others | [design](023-voice-brief.design.md) |
| 024 | [transcription-setup](024-transcription-setup.md) | built | built | deferred | — | — | The user chooses this device (recommended), a server of their own or Flim; asked once after linking and once on the first voice message | [design](024-transcription-setup.design.md) |
| 025 | [custom-server-transcription](025-custom-server-transcription.md) | built | — | — | — | — | Transcribe and summarise through any OpenAI-compatible service the user names | [design](025-custom-server-transcription.design.md) |
| 026 | [on-device-transcription](026-on-device-transcription.md) | built | built | deferred | — | — | Transcribe and summarise with the phone's own models; nothing leaves the device | [design](026-on-device-transcription.design.md) |
| 027 | [flim-transcription](027-flim-transcription.md) | built | — | — | built | — | EU-hosted ZDR service by invitation code; keeps no audio or text | [design](027-flim-transcription.design.md) |

## Wider release

| id | slug | core | ios | android | server | site | intent | design |
|----|------|------|-----|---------|--------|------|--------|--------|
| 028 | [public-site](028-public-site.md) | — | — | — | — | built | flim.me explains Flim, carries its policies and help, and hosts the linking page | [design](028-public-site.design.md) |
| 029 | [wider-distribution](029-wider-distribution.md) | — | deferred | deferred | — | deferred | How Flim reaches people beyond the testers; Google Play on Android, route for iOS still open | [design](029-wider-distribution.design.md) |
| 030 | [app-store-readiness](030-app-store-readiness.md) | — | built | — | — | built | A second iOS release route to TestFlight and the App Store, built now and locked until the licence permissions are in writing | [design](030-app-store-readiness.design.md) |
| 031 | [android-test-distribution](031-android-test-distribution.md) | — | — | deferred | — | deferred | Android testers use Google Play's test tracks, with the same version as a signed APK for people without Google Play | [design](031-android-test-distribution.design.md) |
| 035 | [listener](035-listener.md) | built | built | deferred | — | — | One open connection while Flim is open, so messages appear at once without repeated fetching | [design](035-listener.design.md) |

## Later

| id | slug | core | ios | android | server | site | intent | design |
|----|------|------|-----|---------|--------|------|--------|--------|
| 032 | [account-changes-from-flim](032-account-changes-from-flim.md) | deferred | deferred | deferred | — | — | Pin, mute, archive and mark as unread in Flim, synced to all devices | — |
| 033 | [reaction-doorbell](033-reaction-doorbell.md) | deferred | deferred | deferred | — | — | Reactions ring too, and nothing empty is shown, once Apple allows it | — |
| 036 | [decryption-retry](036-decryption-retry.md) | draft | draft | deferred | — | — | An unreadable message is asked for again from its sender, and a line shows only if no copy comes | [design](036-decryption-retry.design.md) |
