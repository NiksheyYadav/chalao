# Chalao

Windows-first voice/text agent that controls your PC. Light (one ~2.3 MB Rust exe), Hinglish-aware, safe by default, bring-your-own-key **or** fully local. Phone companion planned (docs/PLAN.md section 6).

> Status: PC MVP. Core, LLM clients and the CLI are tested on Linux (51 tests incl. end-to-end runs of the real binary). **The Windows backend compiles for Windows but has not been run on a real PC yet** - see `docs/TESTING-WINDOWS.md`.

## What works
- `chalao run "<task>"` / `chalao listen` (Ctrl+Alt+Space), typed or spoken tasks.
- Reads the foreground window via UI Automation; acts via UIA Invoke / SendInput with a red highlight.
- Approval dialog before send/delete/pay/submit/install, hard blocks for passwords and card numbers, Esc-Esc / any-input stop, audit log.
- Models: OpenAI, Gemini, Anthropic, OpenRouter, Groq, Ollama, LM Studio. Keys in Windows Credential Manager.
- Speech-in: local whisper.cpp server or OpenAI-compatible API; Hinglish fast path works offline with no model.
- `--dry-run` mode (any OS): fake screen from JSON, prints what it would do after the safety gate.

## What is missing
Tray/settings UI, installer + signing, vision fallback, local neural TTS, phone app + link (designed, not built), measured RAM/latency numbers, Windows runtime verification.

## Run
```
# Windows (or cross-build on Linux with mingw: cargo build --release --target x86_64-pc-windows-gnu -p chalao)
cargo build --release -p chalao
chalao doctor
chalao run "notepad kholo"
chalao key set anthropic        # hidden prompt, stored in Credential Manager
chalao listen
```
Try the safety layer anywhere (no Windows needed):
```
cargo test --workspace
cargo run -p chalao -- run --dry-run --screen crates/cli/tests/fixtures/mail.json "notepad kholo"
```

## Layout
`crates/core` brain + safety, `crates/llm` model/STT clients, `crates/win` Windows backend, `crates/cli` the `chalao` binary. Docs in `docs/`, project decisions in `.10x/`.

License: MIT. Inspired by Glide and Opensky (both MIT); no code copied, see NOTICE.
