# Pricing and launch (suggestions only; nothing published, bought or posted)

## Reality check first
Glide and two Opensky projects are free and MIT. A paywall on code that anyone can fork will not hold, so charge for **convenience, reach and support**, not for the core. All price numbers below are hypotheses to validate with ~10 real users before launch.

## Plans
| | **Chalao Free** (forever) | **Chalao Pro** |
|---|---|---|
| Price (suggested) | Rs 0 | **Rs 199/month**, **Rs 1,499/year**, early-bird lifetime **Rs 2,999** for the first ~200 buyers |
| Core agent, Hinglish, full safety layer | yes | yes |
| Own API key (OpenAI, Claude, Gemini, ...) | yes | yes |
| Fully local (Ollama + whisper.cpp) | yes | yes |
| Signed installer + auto-update + tray/settings | basic build from GitHub | yes |
| Managed Hinglish voice + model credits (no key needed) | - | monthly fair-use pool |
| Phone companion, same-Wi-Fi | beta | yes |
| Phone away from home (E2E-encrypted relay) | - | yes |
| Skills/shortcuts sync, priority support (WhatsApp/email) | community | yes |

Why this shape: the free tier is the funnel and the trust story (offline, no account); the paid tier sells the things that cost real money or effort (managed voice/model credits, relay, signing, support). Rs 199 is roughly the price band of an Indian app subscription; the managed-credit pool must be sized from actual cost per user (not measured yet), so cap it and sell top-ups.

Cost to watch: managed speech/LLM usage is the only meaningful variable cost. BYO-key and local users cost nothing to serve.

## Launch plan (all manual steps are Nikshey's call)
1. Measure and fix on a real PC (TESTING-WINDOWS.md). Record a 30-second demo: "notepad kholo, meeting notes likho", then show the Send approval and the Esc-Esc stop. Safety on camera is the differentiator.
2. 10 user interviews / pilots: students and freelancers on mid-range laptops.
3. Pick the name, check trademark and domain availability (not done; no domain bought).
4. Soft launch to a small community first (College/CS Discords, r/developersIndia, Hacker News "Show HN" for the open-source story), then Product Hunt.
5. Paid tier only after a signed installer exists; payments via Razorpay (UPI) when ready.

## Landing page copy (draft)
**Headline:** Bol ke kaam karwao. Your PC, by voice.
**Sub:** Chalao is a tiny Windows app that listens in Hindi, English or Hinglish and does the clicking for you. It asks before it sends, deletes, pays or installs. Press Esc twice and it stops.

**Why Chalao**
- **Hinglish-first.** "Notepad kholo aur meeting notes likho." Works as you speak.
- **Light.** A few-MB app, not a 300 MB download. Built for ordinary laptops.
- **Your choice of brain.** Use your own OpenAI, Claude or Gemini key, or run fully offline with Ollama. Free either way.
- **You stay in charge.** A red frame shows where it acts. Risky steps wait for your Yes. Passwords and card numbers are never typed.
- **Phone too (coming soon).** Speak into your phone, your PC does it.

**FAQ (honest answers)**
- *Is it free?* The core app is free and open source. Pro adds managed voice, phone away-from-home, signed installer and support.
- *Does my screen go to the cloud?* Only if you pick a cloud model, and only the text of the window you are using. With a local model, nothing leaves your PC.
- *Does it work in every app?* Not yet. Apps that draw their own UI (games, some Electron apps) are limited until vision mode ships.
- *Can it make mistakes?* Yes, especially with small local models. That is why risky steps need your approval and you can always stop it.

**Claims to avoid until measured:** "10x faster", "works in any app", "100% private" (cloud mode is not), specific RAM numbers.
