"""Bundle src/*.rs into one file for CodinGame (it accepts a single source file).

Each top-level `mod name;` in src/main.rs is replaced by `mod name { <src/name.rs> }`.
Tests are dropped (CodinGame caps the source at 100 000 characters): the include
`#[cfg(test)] #[path = ...] mod tests;` and a trailing `#[cfg(test)] mod tests { ... }`.
Then comments go and whitespace shrinks (see `minify`); `--plain` keeps them.
Usage: python scripts/bundle-rust.py [--plain]  ->  submission/hypersonic-bot.rs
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
    text = path.read_text(encoding="utf-8-sig")  # a BOM mid-bundle would not compile
    body = TEST_MODULE.sub("", TEST_INCLUDE.sub("", text))
    return f"mod {name} {{\n{body.rstrip()}\n}}\n"


def is_ident(c: str) -> bool:
    return c.isalnum() or c == "_"


def literal_end(src: str, i: int) -> int:
    """End (exclusive) of the string, raw string or char literal starting at `i`, or -1."""
    c = src[i]
    if c == '"':
        j = i + 1
        while src[j] != '"':
            j += 2 if src[j] == "\\" else 1
        return j + 1
    if c == "r" and not (i and is_ident(src[i - 1]) and not (src[i - 1] == "b" and (i < 2 or not is_ident(src[i - 2])))):
        m = re.compile(r'r(#*)"').match(src, i)
        if m:
            return src.index('"' + m.group(1), m.end()) + 1 + len(m.group(1))
    if c == "'":
        if src[i + 1] == "\\":
            return src.index("'", i + 3) + 1
        if src[i + 2] == "'":
            return i + 3
    return -1  # a lifetime, or not a literal


def minify(src: str) -> str:
    """Drops every comment (doc comments too) and collapses whitespace outside literals:
    a run with a newline becomes one newline, any other run one space; lines lose their
    indentation. Tokens and literals are untouched, so the program is the same."""
    out, i, n = [], 0, len(src)

    def space(tok: str) -> None:
        if not out or out[-1] == "\n":
            return
        if out[-1] == " ":
            out[-1] = tok if tok == "\n" else " "
        else:
            out.append(tok)

    while i < n:
        if src.startswith("//", i):
            i = src.find("\n", i)
            i = n if i < 0 else i
        elif src.startswith("/*", i):
            depth, i = 1, i + 2
            while depth:
                if src.startswith("/*", i):
                    depth, i = depth + 1, i + 2
                elif src.startswith("*/", i):
                    depth, i = depth - 1, i + 2
                else:
                    i += 1
            space(" ")
        elif src[i].isspace():
            j = i
            while j < n and src[j].isspace():
                j += 1
            space("\n" if "\n" in src[i:j] else " ")
            i = j
        else:
            end = literal_end(src, i)
            if end < 0:
                end = i + 1
            out.append(src[i:end])
            i = end
    return "".join(out).strip() + "\n"


def main() -> None:
    main_src = (SRC / "main.rs").read_text(encoding="utf-8")
    bundled = MOD_LINE.sub(inline_module, main_src)
    plain = len(bundled)
    if "--plain" not in sys.argv[1:]:
        bundled = minify(bundled)
    if len(bundled) > MAX_CHARS:
        sys.exit(f"bundle: {len(bundled)} characters, over CodinGame's limit of {MAX_CHARS}")
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(bundled, encoding="utf-8")
    print(f"bundled {OUT.relative_to(ROOT)} ({len(bundled.splitlines())} lines, {len(bundled)} of {MAX_CHARS} characters, {plain} before minify)")


if __name__ == "__main__":
    main()
