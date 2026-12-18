# ADR-001: Rust + Windows UI Automation (native), not Tauri/.NET/Python
**Status:** Accepted  **Date:** 2026-12-18  **Feature:** pc-mvp
## Context
User dislikes heavy Python apps; target laptops are mid-range. Needs UIA, global hooks, SendInput, Credential Manager, audio, HTTP.
## Decision
Rust workspace; `windows` crate for Win32/UIA; blocking `ureq` HTTP on worker threads (no tokio); release profile opt-level z + LTO + strip. Core is platform-neutral so logic is testable on Linux CI.
## Alternatives
| Option | Pros | Cons | Why not |
|---|---|---|---|
| Tauri (Rust + WebView2) | nice UI, small vs Electron | WebView2 process cost, two languages | UI is not MVP-critical; can add later as optional shell |
| C#/.NET | best UIA ergonomics (System.Windows.Automation), fast dev | runtime ~ 30-70 MB RAM unless NativeAOT; UIA via COM anyway | considered a strong runner-up; Rust chosen for footprint + cross-compile/test from Linux |
| Electron/Node-style desktop shell | fast UI dev | large installer and RAM (runtime stack of existing competitors was not verified) | against the user's "light" requirement |
| Python | fastest prototyping | heavy, user rejects | explicit non-goal |
## Consequences
+ tiny exe, low RAM, safe core. - UIA COM code in Rust is verbose; Windows behaviour cannot be exercised in this Linux dev container (needs real-PC test script).
## Risks
`windows` crate API churn (pin version); UIA gaps in custom-drawn apps (vision fallback P1).
