# PM decision: chalao pc-mvp
Source: Nikshey's brief (treated as the answered PM checklist; no separate interview).

**Problem:** Voice control of a PC (Skydive/Glide/Opensky class) exists on Mac; on Windows Opensky exists (two MIT projects of that name; one ships a ~275 MB Windows installer), and nothing treats Hinglish, low resource use and a phone link as first-class.
**Target user (assumption, unvalidated):** Indian Windows laptop users (students, freelancers, small-business owners) who mix Hindi/English, own mid-range laptops, are price sensitive, and may be wary of cloud-only AI.
**Edge:** (1) native, small, light (Rust, no Python/Electron); (2) Hinglish; (3) BYO key OR fully local (Ollama + whisper.cpp), free/offline; (4) deeper safety gate than competitors; (5) phone <-> PC (phase 2).

## MVP (P0) - PC only
- Hotkey starts a task (typed or voice); instant stop (Esc-Esc / any real input / tray).
- Reads foreground window via Windows UI Automation as compact text.
- Acts via UIA invoke/SendInput with a visible highlight of the target.
- Approval before send / delete / pay / submit / install; never types passwords or card numbers.
- Providers: OpenAI-compatible (OpenAI, Gemini, Ollama, LM Studio), Anthropic. Keys in Credential Manager.
- Hinglish fast path (offline, no model) for simple commands.
- Local audit log (no typed text content).
## P1: voice in/out (cloud + whisper.cpp), vision fallback (screenshots), tray UI/installer.
## P2: phone companion (see ADR / PLAN), Android accessibility/ADB.
## P3 / not building now: iPhone UI control, macOS/Linux, accounts/cloud backend, skill marketplace.

## Success criteria (to validate once a Windows PC is available)
- 8/10 scripted simple tasks (open app, type in Notepad, search, window moves) succeed with a local 7-8B vision-less model + fast path.
- Idle RAM < 60 MB, exe < 10 MB, cold start < 1 s (measure on real PC).
- 0 unapproved executions of send/delete/pay/submit/install actions in the red-team script (docs/TESTING-WINDOWS.md).
- Stop latency < 300 ms from Esc-Esc.

## Risks
Competitor Opensky is MIT and already covers Windows+BYOK+local; our edge must be real, not claimed. UIA coverage is weak for Electron/games/canvas apps (needs vision fallback). Local small models are unreliable at multi-step UI tasks.
