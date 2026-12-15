"""Check repository Markdown links and heading anchors without network access."""
from pathlib import Path
import re
import subprocess
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]


def headings(path):
    anchors = set()
    for heading in re.findall(r"^#{1,6} +(.+)$", path.read_text(encoding="utf-8"), re.M):
        base = re.sub(r"[^\w -]", "", heading.strip().lower()).replace(" ", "-")
        anchor = base
        suffix = 0
        while anchor in anchors:
            suffix += 1
            anchor = f"{base}-{suffix}"
        anchors.add(anchor)
    return anchors


def main():
    files = set(subprocess.check_output(
        ["git", "ls-files", "-z"], text=True, cwd=ROOT
    ).split("\0"))
    cache = {}
    errors = 0
    checked = 0
    for name in sorted(files):
        if not name.endswith(".md"):
            continue
        doc = ROOT / name
        for n, line in enumerate(doc.read_text(encoding="utf-8").splitlines(), 1):
            if re.search(r"/home/[^/\s]+/|/Users/[^/\s]+/|[A-Za-z]:[\\/]Users[\\/]", line):
                print(f"{name}:{n} contains a machine-specific home directory")
                errors += 1
            for raw in re.findall(r"\]\(<?([^)>]+)>?\)", line):
                url = urlsplit(raw)
                if url.scheme in ("https", "http", "mailto"):
                    continue
                checked += 1
                target = doc.parent / unquote(url.path) if url.path else doc
                resolved = target.resolve()
                relative = resolved.relative_to(ROOT) if resolved.is_relative_to(ROOT) else None
                if (url.scheme or url.netloc or url.path.startswith("/") or relative is None
                        or relative.as_posix() not in files or not target.is_file()):
                    print(f"{name}:{n} unavailable repository file {raw}")
                    errors += 1
                elif url.fragment and target.suffix == ".md":
                    if target not in cache:
                        cache[target] = headings(target)
                    if unquote(url.fragment) not in cache[target]:
                        print(f"{name}:{n} missing heading {raw}")
                        errors += 1
    print(f"Checked {checked} local links, {errors} issues")
    return int(errors > 0)


if __name__ == "__main__":
    sys.exit(main())
