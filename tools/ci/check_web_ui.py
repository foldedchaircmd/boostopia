#!/usr/bin/env python3
"""Syntax-check every inline JavaScript block in the bundled Redline Web UI."""

from __future__ import annotations

from html.parser import HTMLParser
from pathlib import Path
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[2]
HTML = ROOT / "web" / "index.html"


class ScriptCollector(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=False)
        self._script_type: str | None = None
        self._parts: list[str] = []
        self.scripts: list[tuple[str, str]] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag.lower() != "script" or self._script_type is not None:
            return
        attributes = dict(attrs)
        self._script_type = (attributes.get("type") or "").strip().lower()
        self._parts = []

    def handle_data(self, data: str) -> None:
        if self._script_type is not None:
            self._parts.append(data)

    def handle_endtag(self, tag: str) -> None:
        if tag.lower() != "script" or self._script_type is None:
            return
        script_type = self._script_type
        source = "".join(self._parts)
        if script_type not in {"application/json", "application/ld+json"} and source.strip():
            self.scripts.append((script_type or "text/javascript", source))
        self._script_type = None
        self._parts = []


def main() -> int:
    if not HTML.is_file():
        raise SystemExit(f"Missing bundled Web UI: {HTML}")
    node = shutil.which("node")
    if not node:
        raise SystemExit("Node.js is required to syntax-check the bundled Web UI.")

    source = HTML.read_text(encoding="utf-8")
    parser = ScriptCollector()
    parser.feed(source)
    parser.close()

    if len(parser.scripts) < 2:
        raise SystemExit(f"Expected at least two inline JavaScript blocks; found {len(parser.scripts)}.")

    with tempfile.TemporaryDirectory(prefix="boostopia-web-check-") as temp_dir:
        for index, (script_type, script) in enumerate(parser.scripts, start=1):
            path = Path(temp_dir) / f"inline-{index}.js"
            path.write_text(script, encoding="utf-8")
            result = subprocess.run(
                [node, "--check", str(path)],
                check=False,
                capture_output=True,
                text=True,
            )
            if result.returncode:
                print(f"JavaScript block {index} ({script_type}) failed syntax validation:")
                print(result.stdout)
                print(result.stderr)
                return result.returncode

    required = [
        "boostopia:v1:req|",
        "receiveResponse",
        "receiveNativeEvent",
        "app.connect",
        "settings.set-option",
        "games.set-flag",
    ]
    missing = [marker for marker in required if marker not in source]
    if missing:
        raise SystemExit("Web UI/native bridge markers missing: " + ", ".join(missing))

    print(f"Web UI syntax passed: {len(parser.scripts)} inline JavaScript block(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
