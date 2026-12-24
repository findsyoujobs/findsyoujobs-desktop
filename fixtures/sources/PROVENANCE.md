# Where these fixtures come from

Every email address in a fixture reads `redacted@example.com`. No other word was changed.

| File | What it is | Where it came from |
|---|---|---|
| `fingerprints.json` | 8 real job descriptions with the fingerprint the old app's Python gives each | The old app's scoring bench, `docs/internal/evidence/2026-09-25-scoring-bench/dataset.json`, read on 2026-12-23. `python_fingerprint` is `to_signed64(simhash64(description))` from `sidecar/modules/scraper/fingerprint.py`, run after the redaction |
