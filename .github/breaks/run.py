"""run.py <part> <parts>: breaks 1 rule at a time, and names the tests that fail for each. Ends with an error if a break fails no test."""
import json, pathlib, re, subprocess, sys, time
part, parts = int(sys.argv[1]), int(sys.argv[2])
breaks = json.loads(pathlib.Path(".github/breaks/breaks.json").read_text())
unseen = 0
for one in breaks[part::parts]:
    kept = {path: pathlib.Path(path).read_text() for path, _, _ in one["edits"]}
    began = time.time()
    try:
        for path, old, new in one["edits"]:
            source = pathlib.Path(path).read_text()
            assert source.count(old) == 1, (one["name"], path, source.count(old))
            pathlib.Path(path).write_text(source.replace(old, new))
        try:
            done = subprocess.run(one["command"], capture_output=True, text=True, errors="replace", timeout=900)
            said = re.sub(r"\x1b\[[0-9;]*m", "", done.stdout + done.stderr).splitlines()
        except subprocess.TimeoutExpired as late:
            said = [*(late.stdout or b"").decode(errors="replace").splitlines(), "test result: no end after 900 s FAILED"]
    finally:
        for path, text in kept.items():
            pathlib.Path(path).write_text(text)
    failed = sorted({line.strip()[:200] for line in said if line.startswith("test ") and "FAILED" in line or line.strip().startswith(("FAIL ", "error[", "error: could not"))})
    ends = [line.strip() for line in said if line.startswith("test result") or line.strip().startswith("Tests ")]
    unseen += not failed or not ends
    print("## " + one["name"], f"{time.time() - began:.0f} s", *(failed or ["NO TEST FAILED"]), *ends, sep="\n   ", flush=True)
sys.exit(unseen > 0)
