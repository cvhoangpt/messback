#!/usr/bin/env python3
"""Build the short, plain-text "notes" for latest.json (shown in the in-app update dialog).

Usage: update_notes.py RELEASE_NOTES.md VERSION RELEASE_URL

Takes the "### What's new in VERSION" section of RELEASE_NOTES.md and turns each bullet into a
one-line summary: the bold lead-in ("**Dock badge clears:** ...") if there is one, otherwise the
first sentence. Markdown is stripped. The result stays under 560 characters because 0.2.4 and
older show at most 600 characters of the notes as-is.
"""
import re
import sys

MAX_ITEMS = 5
MAX_ITEM = 90
MAX_TOTAL = 560


def clean(s: str) -> str:
    s = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", s)  # [text](url) -> text
    s = re.sub(r"[*_`]+", "", s)
    s = re.sub(r"[\x00-\x1f\x7f​-‏‪-‮⁦-⁩]", "", s)
    return re.sub(r"\s+", " ", s).strip()


def summarize(item: str) -> str:
    m = re.match(r"\*\*(.+?)\*\*", item)
    if m:
        s = clean(m.group(1)).rstrip(":").strip()
    else:
        s = clean(item)
        s = re.split(r"(?<=[.!?;:])\s| \(", s, maxsplit=1)[0].rstrip(".;:")
    if len(s) > MAX_ITEM:
        s = s[: MAX_ITEM - 1].rsplit(" ", 1)[0] + "…"
    return s


def section(text: str, version: str) -> list[str]:
    items, inside = [], False
    for line in text.splitlines():
        if line.startswith("#"):
            if inside:
                break
            inside = re.match(rf"#+\s*What's new in {re.escape(version)}\s*$", line.strip()) is not None
            continue
        if inside and re.match(r"\s*[-*]\s+", line) and not line.startswith(" "):
            items.append(re.sub(r"^\s*[-*]\s+", "", line))
    return items


def build(text: str, version: str, url: str) -> str:
    items = [summarize(i) for i in section(text, version)]
    items = [i for i in items if i]
    footer = f"Full release notes: {url}"
    extra = 0
    if len(items) > MAX_ITEMS:
        extra, items = len(items) - MAX_ITEMS, items[:MAX_ITEMS]

    def render() -> str:
        if not items:
            return footer
        more = f"\n…and {extra} more" if extra else ""
        body = "\n".join(f"• {i}" for i in items)
        return f"What's new:\n{body}{more}\n\n{footer}"

    out = render()
    while len(out) > MAX_TOTAL and items:
        items.pop()
        extra += 1
        out = render()
    return out


if __name__ == "__main__":
    path, version, url = sys.argv[1:4]
    print(build(open(path, encoding="utf-8").read(), version, url))
