# licensing

Permissions that the App Store and TestFlight need (decision 030). Nothing goes to Apple while any of them is missing.

- `permissions.json`: the list. Each entry says whose code it is, what is needed, and, once someone entitled has given it in writing, who gave it, when, and where the text is kept. `given` stays `false` until then.
- `check.sh`: exits 0 only if every entry is given. The release script runs it before it uploads anything, and it is the lock of decision 030. It is not enough on its own: uploading also needs an explicit choice by the person making the release.
- `request-signal.md` and `request-whisperfish.md`: drafts of what to ask. They are not sent. Sending them is Panu's own act.
- `flim-additional-permission.DRAFT.md`: a draft of the additional permission under section 7 of the AGPL for Flim's own code. It has no effect until Panu has read it, chosen the words and published it next to `LICENSE`, and it should be looked at by someone who knows licences.

If a permission is withdrawn, set its `given` back to `false`: the lock closes and Flim is taken off sale.
