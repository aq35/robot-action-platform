#!/usr/bin/env python3
"""Print GitHub blob URLs for files under docs/ on origin/main."""

import argparse
from pathlib import Path
import subprocess
from urllib.parse import quote


ROOT = Path(__file__).resolve().parents[1]
BLOB_URL = "https://github.com/aq35/robot-action-platform/blob/main/"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="*", type=Path, help="Absolute or repository-relative file paths")
    args = parser.parse_args()

    try:
        listing = subprocess.check_output(
            ["git", "ls-tree", "-r", "--name-only", "-z", "origin/main", "--", "docs/"],
            cwd=ROOT,
        )
    except subprocess.CalledProcessError:
        parser.exit(1, "Could not read origin/main. Run git fetch origin and try again.\n")

    available = listing.decode("utf-8").split("\0")[:-1]
    available_set = set(available)
    selected = []
    for path in args.paths:
        try:
            relative = (ROOT / path).resolve().relative_to(ROOT).as_posix()
        except ValueError:
            parser.error(f"Path is outside the repository: {path}")
        if relative not in available_set:
            parser.error(f"File is not under docs/ on origin/main: {path}")
        selected.append(relative)

    for path in selected or available:
        print(BLOB_URL + quote(path))


if __name__ == "__main__":
    main()
