from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[2]
TARGETS = {
    "glossary-grpc-bond": "docs/glossary/grpc.md",
    "glossary-http2": "docs/glossary/grpc.md",
    "glossary-idempotency": "docs/glossary/03-reliability-and-safety.md",
    "git-ff-only": "docs/guides/git-pull-conflicts.md",
    "git-pull-conflicts": "docs/guides/git-pull-conflicts.md",
    "glossary-adr": "docs/glossary/architecture-decisions.md",
    "git-first-push": "docs/guides/git-first-push.md",
    "git-guide": "docs/guides/git-commands.md",
    "glossary-top": "docs/glossary/README.md",
    "glossary-safety": "docs/glossary/03-reliability-and-safety.md",
}
EXTENSIONS = (".png", ".jpg", ".jpeg", ".gif", ".webp")
OPTIMIZERS = {
    ".png": ["optipng", "-quiet", "-o2"],
    ".jpg": ["jpegoptim", "--quiet"],
    ".jpeg": ["jpegoptim", "--quiet"],
    ".gif": ["gifsicle", "--no-ignore-errors", "--batch", "-O2"],
}


def compress_assets():
    for image in sorted((ROOT / "docs/assets").rglob("*")):
        command = OPTIMIZERS.get(image.suffix.lower())
        if not command or image.is_symlink() or not image.is_file():
            continue
        original_size = image.stat().st_size
        with TemporaryDirectory() as directory:
            candidate = Path(directory) / image.name
            shutil.copy2(image, candidate)
            subprocess.run([*command, str(candidate)], check=True, timeout=120)
            compressed_size = candidate.stat().st_size
            if 0 < compressed_size < original_size:
                shutil.copyfile(candidate, image)
                print(f"{image.relative_to(ROOT)}: {original_size} → {compressed_size} bytes")


def main():
    updates = {}
    for key, relative_path in TARGETS.items():
        page = ROOT / relative_path
        assets = ROOT / "docs/assets"
        matches = [
            f"{key}{extension}" for extension in EXTENSIONS
            if (assets / f"{key}{extension}").is_file()
        ]
        if len(matches) > 1:
            raise SystemExit(f"Keep only one image for {key}: {', '.join(matches)}")

        start = f"<!-- AUTO_IMAGE: {key} -->"
        end = "<!-- /AUTO_IMAGE -->"
        pattern = rf"(?ms)^{re.escape(start)}\n.*?^{re.escape(end)}$"
        original = updates.get(page)
        if original is None:
            original = page.read_text(encoding="utf-8")
        lines = [start]
        if matches:
            lines.append(f'<img src="../assets/{matches[0]}" alt="" width="220" />')
        lines.append(end)
        updated, count = re.subn(pattern, "\n".join(lines), original)
        if count != 1:
            raise SystemExit(f"{relative_path}: expected exactly one marker for {key}")
        if updated != original:
            updates[page] = updated

    compress_assets()
    for page, updated in updates.items():
        page.write_text(updated, encoding="utf-8")


if __name__ == "__main__":
    main()
