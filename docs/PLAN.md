# Chalao plan

## 1. Product
Windows-first voice/text agent that sees the foreground window through UI Automation and acts with a visible highlight, approvals for risky effects, and an instant stop. Understands Hinglish. Works with your own key (OpenAI, Claude, Gemini, ...) or fully local (Ollama / LM Studio + whisper.cpp). Phone companion in phase 2.

## 2. Stack and why
**Rust workspace, one small native exe** (2.3 MB measured). See ADR-001 (`.10x/adrs/001-rust-uia-native.md`).
- Light: no Python, no Electron, no async runtime; blocking `ureq` on worker threads; `opt-level=z`, LTO, strip.
- Safe core in a platform-neutral crate so policy, loop, protocol, STT/LLM clients are unit/e2e tested on Linux CI.
- Windows backend via the `windows` crate (UIA COM, SendInput, hooks, Credential Manager). C#/.NET was the runner-up (nicer UIA ergonomics); Tauri can be added later purely as an optional settings/tray shell.

```
chalao (cli)  ->  chalao-core (Action, Snapshot, Policy, Agent loop, fastpath, protocol, keys, audio, audit, secrets)
              ->  chalao-llm  (OpenAI-compatible + Anthropic chat, whisper.cpp / OpenAI STT)
              ->  chalao-win  (UIA reader, SendInput, stop hooks + hotkey, overlay, mic, Credential Manager, approval dialog)
```
Invariant: the Agent is the only caller of `Desktop::execute`, always after fresh snapshot -> `Policy::assess` -> approval -> unchanged-screen check.

## 3. Voice
**In:** hotkey -> `win/mic.rs` (WASAPI via cpal) -> energy VAD ends the utterance -> 16 kHz WAV -> either **local** `whisper-server` (whisper.cpp, `/inference`, no internet) or **cloud** `/audio/transcriptions`. A Hinglish prompt hint is sent ("Roman script"). Open item: pick the model (whisper `small`/`large-v3-turbo` quantized vs a cloud vendor) after real-audio tests; whisper often returns Devanagari for Hindi unless prompted, so test `language=hi`/auto both ways.
**Out:** Windows SAPI via PowerShell `System.Speech` (offline, zero dependency; English voice reads Roman Hindi poorly). Phase 1.5: optional local neural TTS (Piper) or cloud TTS.
**Fast path:** common Hinglish/English commands ("notepad kholo", "volume badhao", "screenshot lo", "save karo") are parsed offline with no model, still through the policy.

## 4. Reading and acting on Windows
- **Read:** foreground window -> `IUIAutomation` control-view walk (<=250 interactive elements, <=1.5 s budget, offscreen/empty filtered) -> `e12 button "Send" @640,512 focused`. Password values never included. Per-DPI aware.
- **Act:** UIA `Invoke` first (no mouse), else SendInput click at element center; typing as Unicode keystrokes (Hindi works); key chords; wheel; `ShellExecuteW` for apps; EnumWindows+SetForegroundWindow for focus.
- **Phase 1.5:** screenshot + vision model fallback for canvas/game/Electron gaps (needs the same policy gate on coordinates, i.e. OCR the target label before clicking).

## 5. MVP scope (PC) vs later
In MVP: everything in `README.md` "What works". Not in MVP: tray UI/settings window, installer + code signing, vision fallback, multi-monitor highlight tuning, learning/skills, auto-update, phone.

## 6. Phase 2: phone <-> PC
Goals: speak on the phone -> PC acts; hand a task phone->PC and PC->phone; Android acting on the phone; iPhone as remote.

**Link (LAN first):** phone app <-> `chalao-link` service inside the PC agent.
1. *Discovery:* mDNS `_chalao._tcp`; also manual IP.
2. *Pairing (once):* PC shows a QR containing {PC static public key, LAN address, 128-bit one-time secret, expiry 2 min}. Phone scans it; both run a **Noise** handshake (`Noise_XXpsk3_25519_ChaChaPoly_BLAKE2s`, PSK = one-time secret) so a LAN attacker who never saw the QR cannot pair. Each side stores the other's static key (PC: Credential Manager / DPAPI; phone: Keystore/Keychain). Short authentication string (6 digits) shown on both screens as a confirm step. Pairing mode is only open while the user clicks "Pair phone" on the PC.
3. *Sessions:* reconnects use `Noise_IK` with the stored keys; per-message AEAD; replay protection via counters. Unpaired or revoked keys are rejected. "Forget phone" deletes the key.
4. *Messages (JSON in the encrypted channel):* `task{text|audio_transcript}`, `stop`, `approval_prompt` (PC -> phone mirror), `status`, `handoff{context}`. All `task`s enter the same `Agent::run(goal, Origin::Phone)`.
5. *Approvals for phone-origin tasks:* shown on the PC (default). Optional setting "approve on phone" requires phone biometrics and is off by default, since a stolen unlocked phone must not be able to approve a payment. Hard denies (passwords, cards) apply regardless.
6. *Off-LAN:* later, via an end-to-end-encrypted relay (the relay sees only ciphertext). That relay is the natural paid feature.
7. *Library:* `snow` (Noise) in a new `chalao-link` crate; phone side in Kotlin (Android) / Swift (iOS) with a Noise implementation, or a shared Rust core via UniFFI.

**Phone acting:** Android accessibility service (same `Desktop` trait implemented over AccessibilityNodeInfo, so the same policy applies) and/or PC-driven ADB; iPhone = Shortcuts/App Intents + remote control only (see RESEARCH.md).

**Handoff:** `handoff{goal, app, url, clipboard}` lets the PC continue what the phone started (open the URL/doc on PC) and vice versa; implemented as a task with context text, no special privileges.

## 7. Milestones
M0 core + safety (done) -> M1 Windows backend on a real PC, fix UIA gaps (next) -> M2 voice (mic + local whisper) -> M3 tray + installer + signing -> M4 vision fallback -> M5 phone pairing + remote task (Android first) -> M6 paid tier.

## 8. Open items for Nikshey
Price points, product name/domain/trademark check, code-signing certificate budget, Hinglish STT choice, whether to publish the repo (MIT) and when.
