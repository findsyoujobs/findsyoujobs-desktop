# Analyse every problem the same way

Moved word for word from rule 5 of [`AGENTS.md`](../AGENTS.md#5-analyse-every-problem-the-same-way). Every bug and every defect gets these 7 steps.

1. **Problem.** 1 sentence: what goes wrong, for whom.
2. **Proof.** The log line, measurement, failing test or `file:line`, each labelled Fact or Hypothesis.
3. **Impact if left.** Who hits it, how often, what it costs.
4. **Why, 5 times.** If a why lands on a cause we can't change, go back 1 level and find one we can.
5. **Top 3 fixes.** Give each one's cost, risk and what it breaks, and mark it root or symptom. If a symptom fix ships, name the root fix and its trigger.
6. **Pick and prove.** The fix, why, and the test that proves it.
7. **Prevention.** The test, type, lint or rule that stops this class of defect.
