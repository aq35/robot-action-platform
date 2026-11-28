"""Check docs/ against the rules in docs/guides/writing-docs.md.

The term table and status labels are read from docs/guides/writing-docs.md, so the rules
live in one place. Only lines added relative to the base ref are checked, so
old documents (e.g. immutable ADRs) do not need to be rewritten to pass.

Usage: python3 .github/scripts/check_docs.py [BASE_REF]   (default: origin/main)
"""

from pathlib import Path
from functools import lru_cache
from html import unescape
import re
import subprocess
import sys
from unicodedata import category
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
GUIDE = ROOT / "docs" / "guides" / "writing-docs.md"
GUIDE_REL = "docs/guides/writing-docs.md"
MAX_LINES = 100

LABEL_RE = re.compile(r"【([^】]{1,4})】")
# Mentions of a term inside 「」 or backticks are allowed (talking about the word).
QUOTED_RE = re.compile(r"「[^」]*」|`[^`]*`")
LIST_WARN_COMMAS = 5
INLINE_LINK_RE = re.compile(r"\]\(\s*(?:<([^>]+)>|([^\s)]+))")
ADR_LINK_RE = re.compile(r"\[(\d{4})\]\((\d{4}-[^/]+\.md)\)")


def markdown_lines(page):
    fence = None
    for lineno, line in enumerate(page.read_text(encoding="utf-8").splitlines(), 1):
        marker = re.match(r"^ {0,3}(`{3,}|~{3,})(.*)$", line)
        if marker:
            token, rest = marker.groups()
            if fence is None:
                fence = token
            elif token.startswith(fence) and not rest.strip():
                fence = None
            continue
        if fence is None:
            yield lineno, line


@lru_cache(maxsize=None)
def heading_anchors(page):
    slugs = set()
    previous = ""
    for _, line in markdown_lines(page):
        heading = re.match(r"^ {0,3}#{1,6}[ \t]+(.+?)(?:[ \t]+#+)?[ \t]*$", line)
        if heading:
            title = heading[1]
        elif previous.strip() and re.fullmatch(r" {0,3}(?:=+|-+)[ \t]*", line):
            title = previous.strip()
        else:
            previous = line
            continue
        previous = ""
        title = re.sub(r"!?\[([^\]]*)\]\([^)]+\)", r"\1", title)
        title = unescape(re.sub(r"</?[A-Za-z][^>]*>", "", title)).lower()
        slug = "".join(
            "-" if char.isspace() else char
            for char in title
            if char.isspace() or char in "-_" or category(char)[0] in "LMN"
        )
        unique = slug
        suffix = 0
        while unique in slugs:
            suffix += 1
            unique = f"{slug}-{suffix}"
        slugs.add(unique)
    return slugs


def check_relative_links():
    errors = 0
    for page in sorted((ROOT / "docs").rglob("*.md")):
        for lineno, line in markdown_lines(page):
            for angle, plain in INLINE_LINK_RE.findall(QUOTED_RE.sub("", line)):
                url = urlsplit(angle or plain)
                if url.scheme or url.netloc or url.path.startswith("/"):
                    continue
                target = page.parent / unquote(url.path) if url.path else page
                if not target.exists():
                    print(f"::error file={page.relative_to(ROOT)},line={lineno}::相対リンク先が見つからない: {url.path}")
                    errors += 1
                    continue
                if target.is_dir():
                    target /= "README.md"
                anchor = unquote(url.fragment)
                if anchor and target.is_file() and target.suffix == ".md" and not re.fullmatch(r"L\d+(?:-L\d+)?", anchor):
                    if anchor not in heading_anchors(target.resolve()):
                        print(f"::error file={page.relative_to(ROOT)},line={lineno}::見出しが見つからない: {url.path}#{anchor}")
                        errors += 1
    return errors


def check_top_level():
    """docs/ 直下には地図の README.md だけを置く。"""
    errors = 0
    for page in sorted((ROOT / "docs").glob("*.md")):
        if page.name != "README.md":
            print(f"::error file={page.relative_to(ROOT)}::docs/ 直下に置かず、種類ごとのフォルダに入れる（docs/README.md の地図）")
            errors += 1
    return errors


def check_size(paths):
    warnings = 0
    for path in sorted(paths):
        page = ROOT / path
        if page.exists():
            count = len(page.read_text(encoding="utf-8").splitlines())
            if count > MAX_LINES:
                print(f"::warning file={path}::{count}行ある（目安は{MAX_LINES}行まで）。節を別の文書に分けられないか確認する")
                warnings += 1
    return warnings


def table_rows(text, heading):
    """Return cells of the first Markdown table under the given ## heading."""
    section = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not section:
        sys.exit(f"{GUIDE_REL}: section '## {heading}' not found")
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


def check_adr_statuses():
    directory = ROOT / "docs/adr"
    index = directory / "README.md"
    index_text = index.read_text(encoding="utf-8")
    states = {state for state, _ in table_rows(index_text, "ADR の状態")}
    rows = table_rows(index_text, "決定一覧")
    adr_files = {adr.name: adr for adr in directory.glob("[0-9][0-9][0-9][0-9]-*.md")}
    indexed = {}
    problems = []
    for row in rows:
        link = ADR_LINK_RE.fullmatch(row[0])
        if len(row) != 5 or link is None or not link[2].startswith(f"{link[1]}-"):
            problems.append(f"無効な ADR 一覧行: {row[0]}")
            continue
        filename = link[2]
        if filename in indexed:
            problems.append(f"{filename}: 一覧に重複している")
        indexed[filename] = row[3]
        if row[3] in {"一部置き換え", "置き換え済み"}:
            replacements = ADR_LINK_RE.findall(row[4])
            if not replacements:
                problems.append(f"{filename}: 置き換え先の ADR が未指定")
            for number, target in replacements:
                if target not in adr_files or target == filename or not target.startswith(f"{number}-"):
                    problems.append(f"{filename}: 無効な置き換え先 {target}")

    for adr in sorted(adr_files.values()):
        status = re.search(r"^## ステータス\n+([^\n]+)", adr.read_text(encoding="utf-8"), re.M)
        value = status[1].strip() if status else ""
        listed = indexed.pop(adr.name, None)
        if value not in states:
            problems.append(f"{adr.name}: 未定義の状態「{value}」")
        if listed != value:
            problems.append(f"{adr.name}: 一覧の状態「{listed or '未掲載'}」と本文の状態「{value}」が一致しない")

    problems.extend(f"{filename}: 一覧の参照先がない" for filename in sorted(indexed))
    for problem in problems:
        print(f"::error file=docs/adr/README.md::{problem}")
    return len(problems)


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
    errors, warnings = check_relative_links() + check_top_level() + check_adr_statuses(), 0
    in_code, touched = {}, set()
    for path, lineno, text in added_lines(base):
        touched.add(path)
        if text.lstrip().startswith("```"):
            in_code[path] = not in_code.get(path, False)
            continue
        if in_code.get(path) or path == GUIDE_REL:
            continue
        unquoted = QUOTED_RE.sub("", text)
        for bad, good in terms.items():
            if bad in unquoted:
                print(f"::error file={path},line={lineno}::「{bad}」ではなく「{good}」と書く（{GUIDE_REL} の用語）")
                errors += 1
        for label in LABEL_RE.findall(unquoted):
            if label not in labels:
                print(f"::error file={path},line={lineno}::状態ラベル【{label}】は未定義（使えるのは {'・'.join(sorted(labels))}）")
                errors += 1
        if not text.lstrip().startswith("|") and unquoted.count("、") >= LIST_WARN_COMMAS:
            print(f"::warning file={path},line={lineno}::読点が{unquoted.count('、')}個ある。箇条書きか表にできないか確認する")
            warnings += 1
    warnings += check_size(touched)
    print(f"docs check: {errors} error(s), {warnings} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
