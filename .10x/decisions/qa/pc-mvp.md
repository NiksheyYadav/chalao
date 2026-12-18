# QA (pc-mvp)
51 automated tests (34 core, 10 llm, 7 e2e of the real binary), all green on Linux. Windows backend: type-checked + cross-compiled only; Wine in the container is broken (a trivial mingw exe also crashes), so no runtime evidence. See reviews/2026-12-18-qa-report.md.
Quality gates before any release: run docs/TESTING-WINDOWS.md T0-T10 on a real PC; measure RAM/latency; red-team script T7 must show zero unapproved risky actions.
