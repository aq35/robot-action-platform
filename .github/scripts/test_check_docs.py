"""Tests for check_docs.py. Run: python3 -m unittest discover -s .github/scripts"""

import contextlib
from datetime import date
import io
from pathlib import Path
import subprocess
import tempfile
import unittest

import check_docs

GUIDE = """# guide

## 状態ラベル

| ラベル | 意味 |
| --- | --- |
| 【現行】 | 今動いている |
| 【案】 | まだ決めていない |

## 用語

| 使わない表記 | 使う表記 |
| --- | --- |
| べき等性 | 冪等性 |
"""

ADR_INDEX = """# ADR 一覧

## ADR の状態

| 状態 | 意味 |
| --- | --- |
| 提案 | レビュー中 |
| 承認 | 有効 |
| 一部置き換え | 一部を変更 |

## 決定一覧

| # | タイトル | 要点 | 状態 | 置き換え先 |
| --- | --- | --- | --- | --- |
| [0001](0001-first.md) | 最初 | 最初の判断 | {status} | {target} |
| [0002](0002-second.md) | 次 | 次の判断 | 承認 | — |
"""

TODAY = date(2026, 11, 28)


def adr(status, review_by=None):
    meta = f'---\nreview_by: "{review_by}"\n---\n\n' if review_by else ""
    return f"{meta}# ADR\n\n## ステータス\n\n{status}\n"


class DocsCheckTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.write("README.md", "# repo\n\n[地図](docs/README.md)\n")
        self.write("docs/README.md", "# 地図\n")
        self.write(check_docs.GUIDE_REL, GUIDE)
        self.write_index("承認", "—")
        self.write("docs/adr/0001-first.md", adr("承認"))
        self.write("docs/adr/0002-second.md", adr("承認"))
        self.write("services/app/main.go", "package main\n")
        self.git("init", "-q")
        self.commit()
        self.saved_root = check_docs.ROOT
        check_docs.ROOT = self.root
        check_docs.heading_anchors.cache_clear()

    def tearDown(self):
        check_docs.ROOT = self.saved_root
        check_docs.heading_anchors.cache_clear()
        self.tmp.cleanup()

    def write(self, rel, text):
        path = self.root / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def write_index(self, status, target):
        self.write(check_docs.ADR_INDEX_REL, ADR_INDEX.format(status=status, target=target))

    def git(self, *args):
        subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

    def commit(self):
        self.git("add", "-A")
        self.git("-c", "user.name=test", "-c", "user.email=test@example.com", "commit", "-qm", "base")

    def check(self):
        self.git("add", "-A")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            errors, warnings = check_docs.run("HEAD", TODAY)
        return errors, warnings, out.getvalue()

    def assertClean(self):
        errors, warnings, out = self.check()
        self.assertEqual((errors, warnings), (0, 0), out)

    # --- 用語・状態ラベル（追加した行だけ） ---

    def test_clean_tree_passes(self):
        self.assertClean()

    def test_banned_term_in_added_line_is_error(self):
        self.write("docs/design/a.md", "# a\n\nべき等性を守る。\n")
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("冪等性", out)

    def test_quoted_mention_of_banned_term_is_allowed(self):
        self.write("docs/design/a.md", "# a\n\n「べき等性」とは書かない。\n")
        self.assertClean()

    def test_banned_term_in_old_line_is_not_checked(self):
        self.write("docs/design/a.md", "# a\n\nべき等性を守る。\n")
        self.commit()
        self.assertClean()

    def test_undefined_label_is_error(self):
        self.write("docs/design/a.md", "# a\n\n【予定】あとで書く。\n")
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("【予定】", out)

    def test_root_readme_is_checked(self):
        self.write("README.md", "# repo\n\nべき等性を守る。\n")
        errors, _, _ = self.check()
        self.assertEqual(errors, 1)

    # --- リンク ---

    def test_missing_link_target_is_error(self):
        self.write("docs/design/a.md", "# a\n\n[b](b.md)\n")
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("b.md", out)

    def test_japanese_heading_anchor_resolves(self):
        self.write("docs/design/b.md", "# b\n\n## 2. 台帳の内部 gRPC\n")
        self.write("docs/design/a.md", "# a\n\n[b](b.md#2-台帳の内部-grpc)\n")
        self.assertClean()

    def test_missing_anchor_is_error(self):
        self.write("docs/design/b.md", "# b\n\n## ある見出し\n")
        self.write("docs/design/a.md", "# a\n\n[b](b.md#ない見出し)\n")
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("ない見出し", out)

    def test_link_from_root_readme_is_checked(self):
        self.write("README.md", "# repo\n\n[x](docs/missing.md)\n")
        errors, _, _ = self.check()
        self.assertEqual(errors, 1)

    # --- 置き場所・大きさ ---

    def test_document_directly_under_docs_is_error(self):
        self.write("docs/extra.md", "# extra\n")
        errors, _, _ = self.check()
        self.assertEqual(errors, 1)

    def test_long_document_is_warning(self):
        self.write("docs/design/long.md", "# long\n" + "".join(f"{i}行目。\n" for i in range(110)))
        errors, warnings, out = self.check()
        self.assertEqual((errors, warnings), (0, 1), out)

    # --- ADR ---

    def test_adr_status_mismatch_is_error(self):
        self.write("docs/adr/0001-first.md", adr("一部置き換え"))
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("一致しない", out)

    def test_partial_replacement_needs_target(self):
        self.write_index("一部置き換え", "—")
        self.write("docs/adr/0001-first.md", adr("一部置き換え"))
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("置き換え先", out)

    def test_partial_replacement_with_target_passes(self):
        self.write_index("一部置き換え", "[0002](0002-second.md)（一部）")
        self.write("docs/adr/0001-first.md", adr("一部置き換え"))
        self.assertClean()

    # --- covers（コードと文書の対応） ---

    def write_covering_doc(self, pattern="services/app/**"):
        self.write("docs/architecture/app.md", f"---\ncovers:\n  - {pattern}\n---\n\n# app\n")

    def test_code_change_without_doc_change_is_warning(self):
        self.write_covering_doc()
        self.commit()
        self.write("services/app/main.go", "package main\n\nfunc main() {}\n")
        errors, warnings, out = self.check()
        self.assertEqual((errors, warnings), (0, 1), out)
        self.assertIn("services/app/main.go", out)

    def test_code_change_with_doc_change_passes(self):
        self.write_covering_doc()
        self.commit()
        self.write("services/app/main.go", "package main\n\nfunc main() {}\n")
        self.write("docs/architecture/app.md", "---\ncovers:\n  - services/app/**\n---\n\n# app\n\n更新した。\n")
        self.assertClean()

    def test_covers_pattern_matching_nothing_is_error(self):
        self.write_covering_doc("services/gone/**")
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("services/gone/**", out)

    # --- review_by（見直し期限） ---

    def test_draft_prd_needs_review_by(self):
        self.write("docs/prd/a.md", "---\nstatus: draft\nreview_by: null\n---\n\n# a\n")
        errors, _, out = self.check()
        self.assertEqual(errors, 1)
        self.assertIn("review_by", out)

    def test_proposed_adr_needs_review_by(self):
        self.write_index("提案", "—")
        self.write("docs/adr/0001-first.md", adr("提案"))
        errors, _, _ = self.check()
        self.assertEqual(errors, 1)

    def test_past_review_by_is_warning(self):
        self.write_index("提案", "—")
        self.write("docs/adr/0001-first.md", adr("提案", review_by="2026-11-01"))
        errors, warnings, out = self.check()
        self.assertEqual((errors, warnings), (0, 1), out)

    def test_future_review_by_passes(self):
        self.write_index("提案", "—")
        self.write("docs/adr/0001-first.md", adr("提案", review_by="2026-12-31"))
        self.assertClean()


if __name__ == "__main__":
    unittest.main()
