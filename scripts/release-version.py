"""Set the release version only in a disposable GitHub Actions checkout."""
import os
import re
import sys
import tomllib
from pathlib import Path


def stable(tag):
    if not re.fullmatch(r"v(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)", tag) or len(tag) > 25:
        raise SystemExit(f"Expected a stable vMAJOR.MINOR.PATCH tag, got {tag!r}")
    return tuple(map(int, tag[1:].split(".")))


def stamp(path, pattern, replacement):
    text = path.read_text(encoding="utf-8")
    updated, count = re.subn(pattern, replacement, text, flags=re.MULTILINE)
    if count != 1:
        raise SystemExit(f"Expected a single version field in {path}")
    path.write_text(updated, encoding="utf-8")


if __name__ == "__main__":
    if os.getenv("GITHUB_ACTIONS") != "true":
        raise SystemExit("Run in a GitHub Actions checkout only.")
    tag = sys.argv[1]
    version = stable(tag)
    if len(sys.argv) > 2 and version <= stable(sys.argv[2]):
        raise SystemExit("The tag must be newer than the latest stable release.")
    root = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))
    for member in root["workspace"]["members"]:
        stamp(Path(member) / "Cargo.toml", r'^version = "[^"]+"$', f'version = "{tag[1:]}"')
    stamp(Path("scripts/install.ps1"), r'^\$SCRIPT_VERSION = "v[^"]+"$', f'$SCRIPT_VERSION = "{tag}"')
    print(f"Prepared {tag} for {len(root['workspace']['members'])} packages")
