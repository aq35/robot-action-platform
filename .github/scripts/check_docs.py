"""Check added/changed lines in docs/*.md against the rules in docs/README.md.

The term table and status labels are read from docs/README.md, so the rules
live in one place. Only lines added relative to the base ref are checked, so
old documents (e.g. immutable ADRs) do not need to be rewritten to pass.

Usage: python3 .github/scripts/check_docs.py [BASE_REF]   (default: origin/main)
"""

from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
GUIDE = ROOT / "docs" / "README.md"

LABEL_RE = re.compile(r"【([^】]{1,4})】")
# Mentions of a term inside 「」 or backticks are allowed (talking about the word).
QUOTED_RE = re.compile(r"「[^」]*」|`[^`]*`")
LIST_WARN_COMMAS = 5


def table_rows(text, heading):
    """Return cells of the first Markdown table under the given ## heading."""
    section = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not section:
        sys.exit(f"docs/README.md: section '## {heading}' not found")
    rows = []
    for line in section.group(1).splitlines():
        if not line.startswith("|"):
            if rows:
                break
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if set("".join(cells)) <= set("- :"):
            continue
        rows.append(cells)
    return rows[1:]  # drop header


def load_rules():
    text = GUIDE.read_text(encoding="utf-8")
    terms = {bad: good for bad, good in table_rows(text, "用語")}
    labels = {LABEL_RE.search(row[0]).group(1) for row in table_rows(text, "状態ラベル")}
    return terms, labels


def added_lines(base):
    merge_base = subprocess.run(
        ["git", "merge-base", base, "HEAD"], cwd=ROOT, capture_output=True, text=True
    ).stdout.strip() or base
    diff = subprocess.run(
        ["git", "diff", "--unified=0", "--no-color", merge_base, "--", "docs/*.md", "docs/**/*.md"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout
    path, lineno = None, 0
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@"):
            lineno = int(re.search(r"\+(\d+)", line).group(1))
        elif line.startswith("+") and path:
            yield path, lineno, line[1:]
            lineno += 1


def main():
    base = sys.argv[1] if len(sys.argv) > 1 else "origin/main"
    terms, labels = load_rules()
    errors = warnings = 0
    in_code = {}
    for path, lineno, text in added_lines(base):
        if text.lstrip().startswith("```"):
            in_code[path] = not in_code.get(path, False)
            continue
        if in_code.get(path) or path == "docs/README.md":
            continue
        unquoted = QUOTED_RE.sub("", text)
        for bad, good in terms.items():
            if bad in unquoted:
                print(f"::error file={path},line={lineno}::「{bad}」ではなく「{good}」と書く（docs/README.md の用語）")
                errors += 1
        for label in LABEL_RE.findall(unquoted):
            if label not in labels:
                print(f"::error file={path},line={lineno}::状態ラベル【{label}】は未定義（使えるのは {'・'.join(sorted(labels))}）")
                errors += 1
        if not text.lstrip().startswith("|") and unquoted.count("、") >= LIST_WARN_COMMAS:
            print(f"::warning file={path},line={lineno}::読点が{unquoted.count('、')}個ある。箇条書きか表にできないか確認する")
            warnings += 1
    print(f"docs check: {errors} error(s), {warnings} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
