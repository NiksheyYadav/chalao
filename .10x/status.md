# Status (2026-12-18)
Phase: Verification done for what can be verified in this container; Delivery NOT done (no installer/CI/signing).
- Built: core, llm, win, cli (see decisions/sde/pc-mvp.md). 51 tests green. chalao.exe cross-built (2.3 MB).
- Unverified: all Windows runtime behaviour (needs real PC; docs/TESTING-WINDOWS.md).
- Not built: phone link/app, tray UI, vision fallback, installer, CI.
- Commits are local only; nothing pushed, nothing published.
