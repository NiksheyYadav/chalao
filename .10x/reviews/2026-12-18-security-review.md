# Security review 2026-12-18 (self-review, no external audit)

| Area | Finding | Status |
|---|---|---|
| Prompt injection | Policy independent of model; screen text labelled as data; risky actions need human yes | mitigated, heuristic lexicon |
| Approval bypass via typing | newline in text -> Enter | fixed (hard deny) |
| Approval bypass via generic buttons | "Yes/OK/Next" in risky dialog | fixed |
| Stale element ids / TOCTOU | fresh snapshot per action + window re-check after approval | mitigated (title/app only, not element identity) |
| Credentials | typed passwords/cards denied; password values never sent to model; keys in Credential Manager; redaction in errors; refuse key over cleartext http to remote hosts | ok |
| Privacy | no telemetry, no server; cloud mode sends window text (and audio if cloud STT) to the chosen provider; audit log has labels only (FocusWindow/OpenApp labels include the title/app name) | document in UI |
| Input hooks | LL hooks see all keystrokes system-wide; code only reads vkCode/flags and never stores or logs keys; Esc timing uses one atomic | ok, keep reviewed |
| Shell injection | ShellExecute with no shell; shells need approval; powershell TTS gets text via env var | ok |
| Supply chain | few deps (windows, ureq, cpal, serde); no cargo-deny run yet | TODO |
| Phone link | not implemented; design in PLAN.md (Noise XXpsk3 pairing, key pinning, no phone-only approval by default) | design only |
| Elevation | agent cannot act on admin windows (UIPI), by design; never run chalao as admin | document |
| Local model server on LAN | `base_url` can point anywhere the user chooses; cleartext key refused for remote http | ok |

Residual risks: heuristic lexicon misses unusual labels; mouse-move stop (>8 px) can also cancel while waiting for the model; approval dialog is a plain MessageBox (a malicious window could try to cover it; use of MB_TOPMOST helps but not a security boundary).
