# SDE: what was built (pc-mvp)
Crates: core (action, screen, stop, safety, agent, approval, audit, fastpath, protocol, keys, audio, secrets), llm (chat, model adapter, stt), win (uia, input, hooks, overlay, mic, creds, approve, console, desktop), cli (config, headless, main + e2e tests).
Deviations from the spec/plan: no tray/settings UI; TTS via PowerShell System.Speech instead of SAPI COM; vision fallback not built; `Esc` stop is a low-level hook not a registered hotkey (so Esc keeps working in other apps).
Tech debt: Windows modules have no automated tests (cannot run here); UIA walk is DFS with a time budget, not cached; approval dialog is a MessageBox (no rich UI); lexicon heuristic; `doctor` probe code is clumsy; hooks are process-global statics (one agent per process).
DBA: n/a (no database). EM/Senior: tasks were executed in dependency order core -> llm -> win -> cli -> docs.
