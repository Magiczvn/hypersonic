"""Bundle src/*.rs into one file for CodinGame (it accepts a single source file).

Each top-level `mod name;` in src/main.rs is replaced by `mod name { <src/name.rs> }`.
Tests are dropped (CodinGame caps the source at 100 000 characters): the include
`#[cfg(test)] #[path = ...] mod tests;` and a trailing `#[cfg(test)] mod tests { ... }`.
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
# An inline test module is always the last item of its file.
TEST_MODULE = re.compile(r"\n#\[cfg\(test\)\]\nmod tests \{\n.*\Z", re.S)
MAX_CHARS = 100_000


def inline_module(match: re.Match) -> str:
    name = match.group(1)
    path = SRC / f"{name}.rs"
    if not path.is_file():
        sys.exit(f"bundle: missing module file {path}")
    body = TEST_MODULE.sub("", TEST_INCLUDE.sub("", path.read_text(encoding="utf-8")))
    return f"mod {name} {{\n{body.rstrip()}\n}}\n"


def main() -> None:
    main_src = (SRC / "main.rs").read_text(encoding="utf-8")
    bundled = MOD_LINE.sub(inline_module, main_src)
    if len(bundled) > MAX_CHARS:
        sys.exit(f"bundle: {len(bundled)} characters, over CodinGame's limit of {MAX_CHARS}")
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(bundled, encoding="utf-8")
    print(f"bundled {OUT.relative_to(ROOT)} ({len(bundled.splitlines())} lines, {len(bundled)} of {MAX_CHARS} characters)")


if __name__ == "__main__":
    main()
