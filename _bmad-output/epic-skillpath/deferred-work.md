- source_plan: `_bmad-output/epic-skillpath/tickets/story-the-planner-computes-gaps-an-ordered-path-and-path-versions-plan.md`
  summary: ChangeGoal to the current goal (or an equivalent one) appends an identical path version; story 2's goal form should treat it as a no-op.
  evidence: `PathHistory::propose` has no check against the current goal or gaps; the diff is all Kept and the version count goes up by one.
- source_plan: `_bmad-output/epic-skillpath/tickets/story-the-planner-computes-gaps-an-ordered-path-and-path-versions-plan.md`
  summary: The worklog asks for the `Decision: Dn` trailer on the last line, but commits end with the `Co-Authored-By` attribution line; decide the order for future commits.
  evidence: commit 547497b has Decision trailers followed by Co-Authored-By; `git log --grep` still finds it, so the INV-9 check passes.
