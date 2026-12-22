"""Patch the mockup's copy of Onboarding.dc.html so step 1 is the first board.

The canvas calls step 1 Onboarding.dc.html, its own component board. The mockup
opens on Main.dc.html, so the row of links that walks back to step 1 has to name
that file instead. Run: python3 -I patch_onboarding.py <path-to-Onboarding.dc.html>
"""
import sys

path = sys.argv[1]
src = open(path, encoding="utf-8").read()
n = 0


def sub(old, new, count=1):
    global src, n
    found = src.count(old)
    assert found == count, f"hunk {n + 1}: found {found} of {count} for {old[:70]!r}"
    src = src.replace(old, new)
    n += 1


sub("  light: { lang: 'Onboarding.dc.html',", "  light: { lang: 'Main.dc.html',")

open(path, "w", encoding="utf-8").write(src)
print(f"{n} hunks applied, {len(src)} chars")
