# Asking for a message to be sent again: outline

Status: outline, written up as draft decision 036 on 2026-12-24. Date: 2026-12-24. No design yet.

## Why this note exists

Decision 013 says a message that cannot be decrypted shows "A message couldn't be read", after Signal's normal attempt to have it sent again has failed. The core cannot ask for that yet, so the line is not built and a failed decryption leaves nothing in the chat (it is only counted in the log).

## What a decision for it would have to say

- **The request:** when a message from a person cannot be decrypted, the core sends the sender a decryption error message that names the failed message (sender, device, time, and for a one-to-one chat the ratchet key). The sender's devices send it again on a fresh session.
- **The line:** shown at once and replaced when the new copy arrives, or only after a time with no answer. To decide. The stored line must be replaceable by the real message, which the store does not allow today (a second message with the same sender and time is ignored).
- **Duplicates:** a redelivered message that was already stored also fails to decrypt. It must make no request and no line. A first attempt without this check made false lines and was undone.
- **Groups:** a failure in a group's sender-key message is the case the vendored library already can send.
- **Limits:** how many requests for one sender, so a broken session cannot cause a flood.
- **Privacy:** the request goes only to the sender, through Signal. It holds no content. Nothing is logged but the kind of failure.

## What it needs

- libsignal-service-rs has a sender only for the sender-key case. The one-to-one case needs a sibling function that sends a plaintext envelope with the ratchet key. Dependencies on that library are pinned (decision 003), so adding it is a change to the vendored copy and is discussed first.
- The core must keep the sender, device, time and type of an envelope that fails, which it drops today.
- A second test account, to see that Signal's devices answer. A failure is hard to provoke on purpose (for example by resetting a session).

## When to write it

After the Mac step and the live checks. A healthy session rarely fails, so it is not urgent.
