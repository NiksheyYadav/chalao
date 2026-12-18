# CTO decision: chalao pc-mvp
**Build vs buy:** Build. Opensky (MIT) is the closest, but Electron/Node and its own safety model; we reuse ideas, not code (see docs/RESEARCH.md). Forking would inherit the heavy runtime the user dislikes.
**Stack:** Rust, `windows` crate (UIA, SendInput, hooks, Credential Manager), `ureq` for HTTP (no async runtime), cpal for audio. Single small exe. See ADR-001.
**Business:** free local mode + cheap paid tier (docs/PRICING-LAUNCH.md). No server in MVP -> near-zero COGS.
**Constraint:** no publish/purchase/account creation without Nikshey.
