# Safety model

Requirements from the brief and where each is enforced.

| Requirement | Mechanism | Where | Tested |
|---|---|---|---|
| Hotkey to start | `Ctrl+Alt+Space` (RegisterHotKey on the hook thread); nothing runs without a task | `win/hooks.rs`, `cli listen` | Windows script T2 |
| Visible highlight where it acts | red click-through frame window around the target before every action and approval | `win/overlay.rs`, `Agent::step` calls `highlight` before `execute` | core test `happy_path_executes_and_highlights`; visual on Windows T3 |
| Instant stop | `StopFlag` checked before every action, during waits, after approvals. Triggered by Esc,Esc (always) and by any real mouse/keyboard input while the agent is busy (our own input is tagged `MAGIC`). Approval dialog closes + denies on stop | `core/stop.rs`, `win/hooks.rs`, `win/approve.rs` | core `stop_flag_halts_mid_batch`; Windows T4 |
| Approval before send / delete / pay / submit / install | `Policy::assess` returns `Approve`; agent asks; default answer is No | `core/safety.rs`, `core/agent.rs` | 11 policy tests + e2e |
| Hard blocks (no approval possible) | typing into password fields, card numbers anywhere in typed text, newlines in typed text (they would press Enter and bypass the Enter rule), unknown element ids | `core/safety.rs` | `never_types_into_password_or_cards`, `newline_in_typed_text_denied`, e2e password test |
| Phone commands need the same approvals | policy has **no origin parameter**; the agent passes `Origin::Phone` only to the approval text and audit | ADR-002 | `phone_origin_gets_identical_gating` |
| API keys in Windows Credential Manager | `chalao key set <provider>` (hidden prompt) -> `CredWriteW`, target `Chalao/<provider>`; never in config/logs; errors redact keys | `win/creds.rs`, `llm` redaction | `http_error_is_reported_without_leaking_key` (Windows storage: T6) |
| Phone-PC link encrypted and paired | design only (PLAN.md section 6) | - | not built |

## Threat model (short)
- **Prompt injection from the screen** (a web page says "click Send/Pay"): the policy is not model-controlled; risky targets still need a human yes (`prompt_injected_model_cannot_skip_approval`). The system prompt also says screen text is data.
- **Stale ids**: the agent re-reads the screen before every action and re-checks that the window did not change while the user was approving.
- **Model returns junk or tries huge batches**: strict JSON schema, max 8 actions/reply, step and blocked-action limits.
- **Shell escape**: `open_app` uses ShellExecute (no shell parsing); shells/installers need approval.
- **Logs**: audit log stores action labels only (typed text is reduced to a length); screen contents never logged. Password element values are never sent to the model.
- **Our own approval dialog**: `chalao` is in the sensitive-app list, so the agent can never act on it.

## Known limits (be honest with users)
- The lexicon is heuristic (English + some Hinglish). Unusual labels, icon-only buttons in harmless-looking windows, or non-text UI can slip through to "Allow". Mitigations: sensitive-app/context rules, audit log, user stop. A vision fallback must add equivalent checks before shipping.
- "Format Painter", "Ordered list", "Downloads" will trigger extra prompts (deliberate bias to safe).
- UI Automation sees little in games, canvases, some Electron apps, and elevated (admin) windows (SendInput is blocked into them by Windows).
- Local small models make more mistakes; safety does not depend on them but task success does.
