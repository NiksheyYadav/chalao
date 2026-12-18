# Chalao PC MVP - design spec
Status: derived from the user's brief (no interactive brainstorm possible; brief treated as approval of scope). Details: docs/PLAN.md.

## Components
- `chalao-core` (platform-neutral): Action model, Snapshot, Policy (safety), Agent loop, Approver trait, StopFlag, fast path, JSON protocol, audit log, secrets trait.
- `chalao-llm`: HTTP chat providers (OpenAI-compatible, Anthropic) + STT clients.
- `chalao-win`: Windows Desktop backend (UIA, SendInput, overlay highlight, input hooks for stop, Credential Manager, hotkey, TTS).
- `chalao` (cli): `run "<goal>"`, `listen` (hotkey), `doctor`, `key set/clear`.

## Invariants
1. Every action passes `Policy::assess` before `Desktop::execute`; the Agent is the only caller of execute.
2. Policy is a pure function of (action, snapshot); origin (local/phone) is not an input.
3. The model is untrusted. Screen text is untrusted.
4. Stop flag is checked before each action and during waits.

## Open items (need Nikshey)
- Exact price points (suggested INR 199-299/mo, 1,999/yr; see pricing doc).
- Hinglish STT vendor/model choice (Whisper large-v3-turbo local vs Sarvam/other cloud) - needs real audio tests.
- Whether to sign the exe (code-signing certificate costs money; not bought).
- Product name/domain (working name "Chalao"; no domain bought, trademark unchecked).
