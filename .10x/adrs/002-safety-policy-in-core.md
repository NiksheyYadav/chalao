# ADR-002: Safety policy lives in core, is origin-independent, and gates all execution
**Status:** Accepted  **Date:** 2026-12-18  **Feature:** pc-mvp
## Context
Phone commands must need the same approvals as local ones; the model and on-screen text can be adversarial (prompt injection).
## Decision
`Policy::assess(action, snapshot) -> Allow | Approve | Deny` is a pure function in `chalao-core`, takes no origin parameter, and the Agent calls it before every `Desktop::execute`. Deny cases (never approvable): typing into password fields, card numbers anywhere in typed text, newlines in typed text (Enter must go via Key action so the Enter rule applies), unknown element ids. Approve: send/delete/pay/submit/install lexicon (English + Hinglish) on target label, risky keys, shells/installers, icon-only buttons in risky contexts, any action in sensitive apps.
## Alternatives
| Option | Why not |
|---|---|
| Ask the model to self-police (prompt only) | injectable; not enforceable |
| Per-backend checks | phone/PC divergence |
| Allow-list only | too restrictive for general use |
## Consequences
+ one tested place; parity by construction. - lexicon is heuristic: false positives (extra prompts) and possible false negatives (unusual labels, non-text UI); mitigated by sensitive-app/context rules and audit log; screenshot/vision actions in P1 need equivalent checks.
