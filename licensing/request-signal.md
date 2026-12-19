# Draft: a request to Signal

Not sent. Sending it is Panu's own act. The repositories are read from `core/Cargo.lock` on 2026-12-20 and must be read again on the day it is written.

---

Hello,

I am writing about Flim, an independent, open-source messenger (AGPL-3.0, <https://github.com/panuhallfors/flim-messenger>) that links to an existing Signal account as an extra device, in the way Signal Desktop does. It is free of charge, it does not use Signal's name or logo as its own, and it says on every page and in the app that it is independent and not affiliated with Signal. It identifies itself to Signal's servers as Flim.

I have two questions.

**1. Distribution through the App Store and TestFlight.** Flim uses these Signal repositories, at the versions in its lock file:

- `libsignal` v0.108.2, with its crates `libsignal-protocol`, `libsignal-core`, `libsignal-account-keys`, `libsignal-debug`, `libsignal-net-grpc`, `signal-crypto`, `zkgroup`, `zkcredential`, `poksho` and `usernames`
- `SparsePostQuantumRatchet` (`spqr`) v1.7.0

These are licensed under the AGPLv3, which Apple's terms do not fit. Would Signal give Flim written permission to distribute them in Flim through the App Store and TestFlight, for this app and its future versions? A suggested text is below.

> As an additional permission under section 7 of the GNU Affero General Public License, version 3, you may convey a work that combines or links against this program in an application distributed through Apple's App Store or TestFlight, on the terms of those services, provided that you comply with the AGPL in all other respects and the source of the work remains available as the AGPL requires.

**2. An independent client.** Does Signal accept an independent client that links as an extra device and identifies itself as Flim? Apple may ask an app built on another company's service to show that it may use it.

Thank you for your time,
Panu Hällfors
