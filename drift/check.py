#!/usr/bin/env python3
"""Compares this crate's copies of the shared utils with the same files in the other df-core crates.

df-hyperliquid-core, df-lighter-core and df-aster-core each keep their own copy of the decimal, hex,
address and keccak code. This script reads each copy from the other two repos at `main` on GitHub,
removes comments, blank lines, `#[non_exhaustive]` and the crate names, and diffs what is left. The
differences that are known and accepted are stored in `drift/expected/<repo>/<file>.diff`. The check
fails when a diff is not the stored one: a fix made in one copy and not the others, or a new change.

    python3 drift/check.py            check
    python3 drift/check.py --update   store the current differences as the accepted ones
"""

import difflib
import os
import pathlib
import re
import sys
import urllib.request

REPOS = {
    "hyperliquid": "dennisfurrer/df-hyperliquid-core",
    "lighter": "dennisfurrer/df-lighter-core",
    "aster": "dennisfurrer/df-aster-core",
}

# Paths under packages/core/src/utils, the same in all three crates.
FILES = [
    "dec/mod.rs",
    "dec/arith.rs",
    "dec/round.rs",
    "dec/wire.rs",
    "hex.rs",
    "address.rs",
    "sign/keccak.rs",
]

ROOT = pathlib.Path(__file__).resolve().parent.parent
UTILS = ROOT / "packages/core/src/utils"
EXPECTED = ROOT / "drift/expected"


def this_repo():
    manifest = (ROOT / "packages/core/Cargo.toml").read_text()
    name = re.search(r'^name = "df-([a-z]+)-core"', manifest, re.M)
    if name is None or name.group(1) not in REPOS:
        sys.exit("drift: packages/core/Cargo.toml does not name a df-core crate this script knows")
    return name.group(1)


def get(url, headers=None):
    request = urllib.request.Request(url, headers=headers or {})
    with urllib.request.urlopen(request, timeout=30) as answer:
        return answer.read().decode()


# GitHub's raw file host caches a branch for some minutes, so each repo's files are read at the
# commit that `main` names now, which it serves fresh.
COMMITS = {}


def fetch(repo, path):
    if repo not in COMMITS:
        headers = {"Accept": "application/vnd.github.sha"}
        token = os.environ.get("GITHUB_TOKEN")
        if token:
            headers["Authorization"] = f"Bearer {token}"
        COMMITS[repo] = get(f"https://api.github.com/repos/{REPOS[repo]}/commits/main", headers).strip()
    return get(f"https://raw.githubusercontent.com/{REPOS[repo]}/{COMMITS[repo]}/packages/core/src/utils/{path}")


def normal(text):
    text = re.sub(r"df_(hyperliquid|lighter|aster)_core", "CRATE", text)
    lines = []
    for line in text.splitlines():
        kept = line.strip()
        if not kept or kept.startswith("//") or kept == "#[non_exhaustive]":
            continue
        lines.append(line.rstrip() + "\n")
    return lines


def difference(repo, path, theirs, ours):
    return "".join(
        difflib.unified_diff(normal(theirs), normal(ours), f"{repo}/{path}", f"this/{path}", n=1)
    )


def main():
    update = "--update" in sys.argv[1:]
    me = this_repo()
    failed = []
    for repo in REPOS:
        if repo == me:
            continue
        for path in FILES:
            ours = (UTILS / path).read_text()
            found = difference(repo, path, fetch(repo, path), ours)
            stored = EXPECTED / repo / (path.replace("/", "_") + ".diff")
            if update:
                stored.parent.mkdir(parents=True, exist_ok=True)
                stored.write_text(found)
                continue
            accepted = stored.read_text() if stored.exists() else ""
            if found != accepted:
                failed.append((repo, path, accepted, found))
    if update:
        print(f"drift: stored the differences with {', '.join(r for r in REPOS if r != me)}")
        return
    for repo, path, accepted, found in failed:
        print(f"drift: utils/{path} differs from df-{repo}-core's copy in a way that is not accepted.")
        print("Change between the accepted difference and the current one:")
        sys.stdout.writelines(
            difflib.unified_diff(
                accepted.splitlines(keepends=True), found.splitlines(keepends=True), "accepted", "current"
            )
        )
        print()
    if failed:
        print("Port the change to every copy, or run `just drift-accept` if the difference is intended.")
        sys.exit(1)
    print(f"drift: {len(FILES)} files match the accepted differences with the other two crates")


if __name__ == "__main__":
    main()
