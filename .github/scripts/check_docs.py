"""Check docs/ and the root README.md against the repository's documentation rules.

The rules are read from the documents themselves, so they live in one place:
- terms and status labels: docs/guides/writing-docs.md
- ADR states: docs/adr/README.md

Term, label and comma checks look only at lines added since the merge base, so
old documents (e.g. immutable ADRs) do not have to be rewritten to pass.
Link, layout, ADR, coverage and review-date checks look at the whole tree.
The checks themselves are described in docs/guides/docs-checks.md.

Usage: python3 .github/scripts/check_docs.py [BASE_REF]   (default: origin/main)
"""

from datetime import date
from fnmatch import fnmatchcase
from functools import lru_cache
from html import unescape
from pathlib import Path
import re
import subprocess
import sys
from unicodedata import category
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
GUIDE_REL = "docs/guides/writing-docs.md"
ADR_INDEX_REL = "docs/adr/README.md"
README_REL = "README.md"
MAX_LINES = 100
LIST_WARN_COMMAS = 5

LABEL_RE = re.compile(r"【([^】]{1,4})】")
# Mentions of a term inside 「」 or backticks are allowed (talking about the word).
QUOTED_RE = re.compile(r"「[^」]*」|`[^`]*`")
INLINE_LINK_RE = re.compile(r"\]\(\s*(?:<([^>]+)>|([^\s)]+))")
ADR_LINK_RE = re.compile(r"\[(\d{4})\]\((\d{4}-[^/]+\.md)\)")


# --- reading documents -------------------------------------------------------

def doc_pages():
    """All checked pages: the root README.md and every Markdown file under docs/."""
    readme = ROOT / README_REL
    return ([readme] if readme.exists() else []) + sorted((ROOT / "docs").rglob("*.md"))


def rel(page):
    return page.relative_to(ROOT).as_posix()


def split_front_matter(text):
    """Return (front matter lines, number of lines it occupies)."""
    lines = text.splitlines()
    if lines and lines[0] == "---":
        for end in range(1, len(lines)):
            if lines[end] == "---":
                return lines[1:end], end + 1
    return [], 0


def front_matter(page):
    """Parse the small YAML subset used here: `key: value` and `key:` + `  - item` lists."""
    data, key = {}, None
    for line in split_front_matter(page.read_text(encoding="utf-8"))[0]:
        item = re.match(r"^\s+-\s+(.+)$", line)
        if item and key:
            if not isinstance(data.get(key), list):
                data[key] = []
            data[key].append(item[1].strip().strip("\"'"))
            continue
        pair = re.match(r"^([A-Za-z_]+):\s*(.*)$", line)
        if pair:
            key, value = pair[1], pair[2].strip().strip("\"'")
            data[key] = value if value and value != "null" else None
    return data


def markdown_lines(page):
    """Yield (lineno, line) outside front matter and fenced code blocks."""
    text = page.read_text(encoding="utf-8")
    skip = split_front_matter(text)[1]
    fence = None
    for lineno, line in enumerate(text.splitlines(), 1):
        if lineno <= skip:
            continue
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


def table_rows(text, heading, source):
    """Return cells of the first Markdown table under the given ## heading."""
    section = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not section:
        sys.exit(f"{source}: section '## {heading}' not found")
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
    text = (ROOT / GUIDE_REL).read_text(encoding="utf-8")
    terms = {bad: good for bad, good in table_rows(text, "用語", GUIDE_REL)}
    labels = {LABEL_RE.search(row[0]).group(1) for row in table_rows(text, "状態ラベル", GUIDE_REL)}
    return terms, labels


def adr_status(page):
    status = re.search(r"^## ステータス\n+([^\n]+)", page.read_text(encoding="utf-8"), re.M)
    return status[1].strip() if status else ""


# --- git ---------------------------------------------------------------------

def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout


def merge_base(base):
    found = subprocess.run(["git", "merge-base", base, "HEAD"], cwd=ROOT, capture_output=True, text=True)
    return found.stdout.strip() or base


def changed_files(base):
    """Files changed since the merge base, including uncommitted changes to tracked files."""
    return set(git("diff", "--name-only", merge_base(base)).split())


def added_lines(base):
    diff = git("diff", "--unified=0", "--no-color", merge_base(base), "--", "docs/*.md", README_REL)
    path, lineno = None, 0
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("@@"):
            lineno = int(re.search(r"\+(\d+)", line).group(1))
        elif line.startswith("+") and path:
            yield path, lineno, line[1:]
            lineno += 1


# --- whole-tree checks ---------------------------------------------------------

@lru_cache(maxsize=None)
def heading_anchors(page):
    """GitHub-style anchors for every heading in the page."""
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
        unique, suffix = slug, 0
        while unique in slugs:
            suffix += 1
            unique = f"{slug}-{suffix}"
        slugs.add(unique)
    return slugs


def check_relative_links():
    errors = 0
    for page in doc_pages():
        for lineno, line in markdown_lines(page):
            for angle, plain in INLINE_LINK_RE.findall(QUOTED_RE.sub("", line)):
                url = urlsplit(angle or plain)
                if url.scheme or url.netloc or url.path.startswith("/"):
                    continue
                target = page.parent / unquote(url.path) if url.path else page
                if not target.exists():
                    print(f"::error file={rel(page)},line={lineno}::相対リンク先が見つからない: {url.path}")
                    errors += 1
                    continue
                if target.is_dir():
                    target /= "README.md"
                anchor = unquote(url.fragment)
                if anchor and target.is_file() and target.suffix == ".md" and not re.fullmatch(r"L\d+(?:-L\d+)?", anchor):
                    if anchor not in heading_anchors(target.resolve()):
                        print(f"::error file={rel(page)},line={lineno}::見出しが見つからない: {url.path}#{anchor}")
                        errors += 1
    return errors


def check_top_level():
    """docs/ 直下には地図の README.md だけを置く。"""
    errors = 0
    for page in sorted((ROOT / "docs").glob("*.md")):
        if page.name != "README.md":
            print(f"::error file={rel(page)}::docs/ 直下に置かず、種類ごとのフォルダに入れる（docs/README.md の地図）")
            errors += 1
    return errors


def check_adr_statuses():
    directory = ROOT / "docs/adr"
    index_text = (ROOT / ADR_INDEX_REL).read_text(encoding="utf-8")
    states = {state for state, _ in table_rows(index_text, "ADR の状態", ADR_INDEX_REL)}
    adr_files = {adr.name: adr for adr in directory.glob("[0-9][0-9][0-9][0-9]-*.md")}
    indexed, problems = {}, []
    for row in table_rows(index_text, "決定一覧", ADR_INDEX_REL):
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
        value = adr_status(adr)
        listed = indexed.pop(adr.name, None)
        if value not in states:
            problems.append(f"{adr.name}: 未定義の状態「{value}」")
        if listed != value:
            problems.append(f"{adr.name}: 一覧の状態「{listed or '未掲載'}」と本文の状態「{value}」が一致しない")

    problems.extend(f"{filename}: 一覧の参照先がない" for filename in sorted(indexed))
    for problem in problems:
        print(f"::error file={ADR_INDEX_REL}::{problem}")
    return len(problems)


def check_covers(changed):
    """現状の文書の `covers` に書いたコードが変わったのに、文書が変わっていなければ警告する。"""
    errors = warnings = 0
    tracked = set(git("ls-files").split())
    for page in doc_pages():
        patterns = front_matter(page).get("covers") or []
        if isinstance(patterns, str):
            patterns = [patterns]
        path = rel(page)
        for pattern in patterns:
            if not any(fnmatchcase(file, pattern) for file in tracked):
                print(f"::error file={path}::covers の「{pattern}」に一致するファイルがない（コードの移動に合わせて直す）")
                errors += 1
        hits = sorted(f for f in changed if f != path and any(fnmatchcase(f, p) for p in patterns))
        if hits and path not in changed:
            shown = "、".join(hits[:3]) + (" ほか" if len(hits) > 3 else "")
            print(f"::warning file={path}::この文書が説明するコードが変わった（{shown}）。同じ PR で文書の更新が要らないか確認する")
            warnings += 1
    return errors, warnings


def check_review_dates(today):
    """下書きの PRD と提案中の ADR には見直し期限を書き、期限切れを警告する。"""
    errors = warnings = 0
    for page in doc_pages():
        path = rel(page)
        meta = front_matter(page)
        required = (path.startswith("docs/prd/") and meta.get("status") == "draft") or (
            re.match(r"docs/adr/\d{4}-", path) and adr_status(page) == "提案"
        )
        due = meta.get("review_by")
        if required and not due:
            print(f"::error file={path}::見直し期限 review_by を先頭のメタデータに書く（例: review_by: \"2026-12-31\"）")
            errors += 1
        if not due:
            continue
        try:
            deadline = date.fromisoformat(due)
        except ValueError:
            print(f"::error file={path}::review_by「{due}」は YYYY-MM-DD 形式で書く")
            errors += 1
            continue
        if deadline < today:
            print(f"::warning file={path}::見直し期限 {due} を過ぎている。状態を決めるか、期限を更新する")
            warnings += 1
    return errors, warnings


# --- added-line checks ---------------------------------------------------------

def check_size(paths):
    warnings = 0
    for path in sorted(paths):
        page = ROOT / path
        if path != README_REL and page.exists():
            count = len(page.read_text(encoding="utf-8").splitlines())
            if count > MAX_LINES:
                print(f"::warning file={path}::{count}行ある（目安は{MAX_LINES}行まで）。節を別の文書に分けられないか確認する")
                warnings += 1
    return warnings


def check_added_lines(base, terms, labels):
    errors = warnings = 0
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
    return errors, warnings + check_size(touched)


def run(base, today=None):
    terms, labels = load_rules()
    errors = check_relative_links() + check_top_level() + check_adr_statuses()
    warnings = 0
    for e, w in (
        check_added_lines(base, terms, labels),
        check_covers(changed_files(base)),
        check_review_dates(today or date.today()),
    ):
        errors, warnings = errors + e, warnings + w
    return errors, warnings


def main():
    base = sys.argv[1] if len(sys.argv) > 1 else "origin/main"
    errors, warnings = run(base)
    print(f"docs check: {errors} error(s), {warnings} warning(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
