"""Bundle src/*.rs into one file for CodinGame (it accepts a single source file).

Each top-level `mod name;` in src/main.rs is replaced by `mod name { <src/name.rs> }`.
Test-only module includes (`#[cfg(test)] #[path = ...] mod tests;`) are dropped.
Usage: python scripts/bundle-rust.py  ->  submission/hypersonic-bot.rs
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SRC = ROOT / "src"
OUT = ROOT / "submission" / "hypersonic-bot.rs"
MOD_LINE = re.compile(r"^mod (\w+);\s*$", re.M)
TEST_INCLUDE = re.compile(r"#\[cfg\(test\)\]\s*#\[path = \"[^\"]+\"\]\s*mod \w+;\s*")


def inline_module(match: re.Match) -> str:
    name = match.group(1)
    path = SRC / f"{name}.rs"
    if not path.is_file():
        sys.exit(f"bundle: missing module file {path}")
    body = TEST_INCLUDE.sub("", path.read_text(encoding="utf-8"))
    return f"mod {name} {{\n{body.rstrip()}\n}}\n"


def main() -> None:
    main_src = (SRC / "main.rs").read_text(encoding="utf-8")
    bundled = MOD_LINE.sub(inline_module, main_src)
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(bundled, encoding="utf-8")
    print(f"bundled {OUT.relative_to(ROOT)} ({len(bundled.splitlines())} lines)")


if __name__ == "__main__":
    main()
