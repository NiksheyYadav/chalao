# Senior engineer approach notes (pc-mvp)
Keep all decision logic in core; backends are dumb. Fresh snapshot before every action. Blocking HTTP, no async. Use UIA Invoke before synthetic input. Tag synthetic input (dwExtraInfo) so hooks ignore it. Review findings are in .10x/reviews/.
