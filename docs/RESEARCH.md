# Research notes (2026-12-18)

What was verified in this session vs. recalled from background knowledge is marked.

## Competitors

| Project | Platform | Stack | Reads screen | Controls input | Safety | License |
|---|---|---|---|---|---|---|
| **OpenAI Skydive** (verified from news snippets, not first-party) | macOS only (ChatGPT desktop mode) | closed | screen + accessibility (claims "10-17x faster than earlier computer use") | clicks/types/navigates | OpenAI's own policies; details not public | proprietary |
| **Glide** `ashixlab/glide` (verified: read README) | macOS 14+ | Swift 5.10, ~menu-bar app | macOS accessibility tree as compact text (`e12 button "Send" @640,512`), on-device OCR fallback, screenshots with numbered marks | AX actions first, tagged synthetic input otherwise; verifies before/after each action | any real mouse/key cancels; Esc Esc stops; risk judged by effect: delete/send/publish/pay/overwrite ask first; model told never to type passwords and to ignore on-screen instructions; keys in Keychain; no server | **MIT** |
| **Opensky** `Abhishek764/opensky` (verified: product page) | Windows 10/11 | Python package + Windows installer (product page says 275 MB) | screenshots to a vision model | clicks/types/points | "Do it, or show me?" mode, stop control (details not read) | **MIT** |
| **Opensky** `saadkamal/opensky` (verified: README) | macOS, Windows, Linux | desktop app with signed installers; runtime/framework not verified (README only states 130-190 MB auto-updates) | screen via vision model; voice (local speech-to-text by default), 74 languages | opens apps, points, clicks, scrolls, types | local-only mode (1.9 GB download), `SECURITY.md` present (not read) | **MIT** |
| **Freefall** | - | - | **Not found.** Two searches returned nothing relevant; not described here to avoid guessing. Ask Nikshey for a link. | | | |

Takeaways
1. Glide and both Opensky projects are MIT, so ideas and even code could legally be reused with attribution. **This repo copies no code** (everything was written from scratch from the public descriptions); `NOTICE` credits them as inspiration.
2. Opensky already ships Windows + BYO key + local models + voice + signed installers. Our edge must be real: (a) a native Rust binary (2.3 MB `chalao.exe` measured; the other Opensky's Windows installer is advertised at 275 MB and the saadkamal one updates by 130-190 MB downloads; idle RAM still to be measured on a PC), (b) Hinglish as a first-class input (fast path + prompts + speech hints), (c) a safety layer that is a tested pure function independent of the model, (d) the phone link with the same approvals, (e) zero-account offline mode.
3. Design ideas borrowed from Glide's public README: UIA/AX tree as compact text first and vision second; agent-tagged synthetic input so user input can be told apart; stop on any real input; risk by effect; no server.

## Phone <-> PC control options (background knowledge, **not re-verified this session**)
- **Same LAN, our own link** (chosen): phone app sends text/voice-transcript tasks to the PC agent over a paired, encrypted channel. Works for "speak into the phone, PC acts" and "hand task over". No cloud needed.
- **Android acting on the phone**: (1) AccessibilityService can read the UI tree and perform gestures/clicks in other apps; strongest option, but Google Play restricts non-accessibility uses of the API, so distribution is likely sideload/F-Droid or a declared accessibility tool. (2) ADB over Wi-Fi ("wireless debugging", Android 11+) driven from the PC: no phone app needed, `uiautomator dump` + `input tap/text`, needs a one-time pairing by the user; good for a developer-ish phase 2a. (3) MediaProjection for screenshots (vision fallback). (4) Shizuku for elevated shell without root.
- **iPhone**: no public API lets one app read or tap another app's UI. Realistic: Shortcuts / App Intents ("run my Chalao shortcut", open URLs, set timers, send via share sheet), Siri hand-off, and the phone acting only as a remote microphone/remote control for the PC. Screen mirroring + vision would be read-only. Plan iPhone as "remote control + Shortcuts", never "agent on iPhone".
- **Existing PC-side remote options** (not used): Microsoft Phone Link, KDE Connect (GPL), Tailscale/WireGuard for off-LAN reach.

## Reuse checks
- `windows` crate: MIT/Apache-2.0. `ureq`, `cpal` (Apache-2.0), `serde`: permissive. See `Cargo.lock`; run `cargo deny`/`cargo license` before any public release.
