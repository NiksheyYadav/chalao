# CTO decision: chalao pc-mvp
**Build vs buy:** Build. Opensky (MIT, two projects with that name) is the closest; one is a Python package with a ~275 MB Windows installer, the other a cross-platform desktop app whose runtime was not verified (see docs/RESEARCH.md). We reuse ideas, not code; a fork would inherit their runtime and safety model.
**Stack:** Rust, `windows` crate (UIA, SendInput, hooks, Credential Manager), `ureq` for HTTP (no async runtime), cpal for audio. Single small exe. See ADR-001.
**Business:** free local mode + cheap paid tier (docs/PRICING-LAUNCH.md). No server in MVP -> near-zero COGS.
**Constraint:** no publish/purchase/account creation without Nikshey.
