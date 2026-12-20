# Copyright 2026 Google LLC
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#      http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
"""Ensure all deleted files have a redirect entry.

First, the code finds all deleted ".md" files under the "src/" directory between
the current working copy and the specificed commit/branch.

Next, for each deleted ".md" file it searches for a corresponding entry in
"book.toml" under the "[output.html.redirect]" section. The ".md" extension
should be swapped with a ".html" extension and a "src/" prefix add to it.
Any deleted ".md" file that is not found is printed to stdout.

If any deleted ".md" files are missing a redirect entry, the script exits with
a value of 1. Otherwise, it exits with a value of 0.

Usage:
check-redirects.py <root directory of the repository> <commit to compare (e.g. origin/main)>
"""

import os
import re
import stat
import subprocess
import sys

try:
    import tomllib
except ImportError:
    tomllib = None

# NOTE: Update INVALID_FILE_EXTENSION_ERROR if ALLOWED_REDIRECT_EXTENSIONS is modified
ALLOWED_REDIRECT_EXTENSIONS = [".html", ""]
INVALID_FILE_EXTENSION_ERROR = f'Invalid file extension. Path must be a directory or a file ending in ".html".'
MAX_BOOK_TOML_BYTES = 4 * 1024 * 1024
REDIRECT_SECTION = ["output", "html", "redirect"]


class InvalidRedirectEntry:

    def __init__(self, line, error):
        self.line = line
        self.error = error

    def __str__(self):
        return f"{self.line} ({self.error})"


def is_safe_relative_redirect(path):
    if (not path or "\0" in path or "\\" in path or ":" in path or "?" in path
            or "#" in path or any(
                ord(ch) < 0x20 or ord(ch) == 0x7F or ch.isspace()
                for ch in path)):
        return False
    if os.path.isabs(path) or path.startswith("/"):
        return False
    return True


def is_within_directory(path, root):
    root_real = os.path.realpath(root)
    path_real = os.path.realpath(path)
    return path_real == root_real or path_real.startswith(root_real + os.sep)


def has_symlink_component(path, root):
    root_real = os.path.realpath(root)
    if os.path.islink(root):
        return True
    rel = os.path.relpath(path, root)
    if rel == ".":
        return False
    current = root_real
    for part in rel.split(os.sep):
        if part in ("", "."):
            continue
        if part == "..":
            return True
        current = os.path.join(current, part)
        if os.path.islink(current):
            return True
    return False


def replace_suffix(value, old_suffix, new_suffix):
    if value.endswith(old_suffix):
        return value[:-len(old_suffix)] + new_suffix
    return value


def md_to_html_redirect_source(md_file):
    rel = md_file[len("src/"):] if md_file.startswith("src/") else md_file
    return replace_suffix(rel, ".md", ".html")


def html_redirect_target_to_md(redirect_source, redirect_target):
    if not (is_safe_relative_redirect(redirect_source)
            and is_safe_relative_redirect(redirect_target)):
        return None
    if os.path.islink("src"):
        return None

    source_parts = redirect_source.split("/")
    if any(part in ("", ".", "..") for part in source_parts):
        return None

    redirect_target_md_file = replace_suffix(redirect_target, ".html", ".md")
    target_stripped = (redirect_target_md_file[:-1]
                       if redirect_target_md_file.endswith("/") else
                       redirect_target_md_file)
    if not target_stripped:
        return None
    target_parts = target_stripped.split("/")
    if any(part == "" for part in target_parts):
        return None

    resolved_parts = list(source_parts[:-1])
    for part in target_parts:
        if part == ".":
            continue
        if part == "..":
            if not resolved_parts:
                return None
            resolved_parts.pop()
        else:
            resolved_parts.append(part)

    candidate = (os.path.join("src", *resolved_parts)
                 if resolved_parts else "src")
    if not is_within_directory(candidate, "src"):
        return None
    if has_symlink_component(candidate, "src"):
        return None
    return candidate


def parse_toml_string(text, start=0):
    if start >= len(text):
        raise ValueError("Expected TOML string")
    quote = text[start]
    if quote == "'":
        if text.startswith("'''", start):
            raise ValueError(
                "Multiline literal strings are not supported here")
        end = text.find("'", start + 1)
        if end == -1:
            raise ValueError("Unterminated literal string")
        return text[start + 1:end], end + 1
    if quote == '"':
        if text.startswith('"""', start):
            raise ValueError("Multiline basic strings are not supported here")
        out = []
        idx = start + 1
        while idx < len(text):
            ch = text[idx]
            if ch == '"':
                return "".join(out), idx + 1
            if ch == "\\":
                idx += 1
                if idx >= len(text):
                    raise ValueError("Unterminated escape sequence")
                esc = text[idx]
                simple = {
                    "b": "\b",
                    "t": "\t",
                    "n": "\n",
                    "f": "\f",
                    "r": "\r",
                    '"': '"',
                    "\\": "\\",
                }
                if esc in simple:
                    out.append(simple[esc])
                    idx += 1
                elif esc in ("u", "U"):
                    width = 4 if esc == "u" else 8
                    hex_digits = text[idx + 1:idx + 1 + width]
                    if len(hex_digits) != width or not re.fullmatch(
                            r"[0-9A-Fa-f]+", hex_digits):
                        raise ValueError("Invalid Unicode escape")
                    codepoint = int(hex_digits, 16)
                    if codepoint > 0x10FFFF or 0xD800 <= codepoint <= 0xDFFF:
                        raise ValueError("Invalid Unicode scalar value")
                    out.append(chr(codepoint))
                    idx += 1 + width
                else:
                    raise ValueError(f"Unsupported escape sequence \\{esc}")
            else:
                out.append(ch)
                idx += 1
        raise ValueError("Unterminated basic string")
    raise ValueError("Expected quoted TOML string")


def parse_toml_key_path(text):
    keys = []
    idx = 0
    n = len(text)
    while True:
        while idx < n and text[idx] in " \t":
            idx += 1
        if idx >= n:
            raise ValueError(f"Empty TOML key segment in {text!r}")
        if text[idx] in ('"', "'"):
            key, idx = parse_toml_string(text, idx)
            keys.append(key)
        else:
            start = idx
            while idx < n and re.match(r"[A-Za-z0-9_-]", text[idx]):
                idx += 1
            if idx == start:
                raise ValueError(f"Invalid TOML bare key in {text!r}")
            keys.append(text[start:idx])
        while idx < n and text[idx] in " \t":
            idx += 1
        if idx == n:
            return keys
        if text[idx] == ".":
            idx += 1
        else:
            raise ValueError(f"Unexpected character in TOML key {text!r}")


def split_unquoted_first(text, delimiter):
    in_basic = False
    in_literal = False
    escaped = False
    for idx, ch in enumerate(text):
        if in_basic:
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_basic = False
        elif in_literal:
            if ch == "'":
                in_literal = False
        elif ch == '"':
            in_basic = True
        elif ch == "'":
            in_literal = True
        elif ch == delimiter:
            return text[:idx], text[idx + 1:]
    return None


def split_top_level_commas(text):
    items = []
    start = 0
    in_basic = False
    in_literal = False
    escaped = False
    depth = 0
    for idx, ch in enumerate(text):
        if in_basic:
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_basic = False
        elif in_literal:
            if ch == "'":
                in_literal = False
        elif ch == '"':
            in_basic = True
        elif ch == "'":
            in_literal = True
        elif ch in "[{":
            depth += 1
        elif ch in "]}":
            depth -= 1
            if depth < 0:
                raise ValueError(
                    "Unbalanced closing delimiter in inline table")
        elif ch == "," and depth == 0:
            items.append(text[start:idx])
            start = idx + 1
    if in_basic or in_literal or depth != 0:
        raise ValueError("Unterminated inline table")
    tail = text[start:]
    if tail.strip():
        items.append(tail)
    return items


def parse_toml_string_exact(text):
    stripped = text.strip()
    value, end = parse_toml_string(stripped, 0)
    if stripped[end:].strip():
        raise ValueError("Unexpected trailing tokens after string value")
    return value


def update_bracket_depth(text, depth):
    in_basic = False
    in_literal = False
    escaped = False
    for ch in text:
        if in_basic:
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_basic = False
        elif in_literal:
            if ch == "'":
                in_literal = False
        elif ch == '"':
            in_basic = True
        elif ch == "'":
            in_literal = True
        elif ch == "[":
            depth += 1
        elif ch == "]":
            depth = max(0, depth - 1)
    return depth


def consume_multiline_string_body(line, idx, quote_delim):
    """Advance past a TOML multiline string body on a single line.

    Returns (next_idx, closed).
    """
    quote_char = quote_delim[0]
    n = len(line)
    while idx < n:
        ch = line[idx]
        if quote_char == '"' and ch == "\\":
            idx += 2
            continue
        if line.startswith(quote_delim, idx):
            end = idx
            while end < n and line[end] == quote_char:
                end += 1
            if end - idx > 5:
                raise ValueError(
                    "Invalid closing delimiter in multiline string")
            return end, True
        idx += 1
    return n, False


def scan_toml_line(line, multiline_quote):
    """Strip comments and multiline string interiors from a TOML line.

    Returns (code_text, updated_multiline_quote).
    """
    out = []
    idx = 0
    n = len(line)

    if multiline_quote is not None:
        idx, closed = consume_multiline_string_body(line, idx, multiline_quote)
        if not closed:
            return "", multiline_quote
        multiline_quote = None

    in_basic = False
    in_literal = False
    escaped = False
    while idx < n:
        ch = line[idx]
        if in_basic:
            out.append(ch)
            if escaped:
                escaped = False
            elif ch == "\\":
                escaped = True
            elif ch == '"':
                in_basic = False
            idx += 1
        elif in_literal:
            out.append(ch)
            if ch == "'":
                in_literal = False
            idx += 1
        elif line.startswith('"""', idx):
            out.append('"""')
            idx, closed = consume_multiline_string_body(line, idx + 3, '"""')
            if closed:
                out.append('"""')
            else:
                multiline_quote = '"""'
                break
        elif line.startswith("'''", idx):
            out.append("'''")
            idx, closed = consume_multiline_string_body(line, idx + 3, "'''")
            if closed:
                out.append("'''")
            else:
                multiline_quote = "'''"
                break
        elif ch == '"':
            in_basic = True
            out.append(ch)
            idx += 1
        elif ch == "'":
            in_literal = True
            out.append(ch)
            idx += 1
        elif ch == "#":
            break
        else:
            out.append(ch)
            idx += 1

    return "".join(out), multiline_quote


def extract_inline_table_redirects(prefix_path, table_text, raw_line, entries,
                                   invalid_entries):
    """Recursively extract [output.html.redirect] entries from inline tables."""
    stripped = table_text.strip()
    if not stripped.startswith("{"):
        if prefix_path == REDIRECT_SECTION:
            invalid_entries.append(
                InvalidRedirectEntry(
                    raw_line.strip(),
                    "[output.html.redirect] must be a table of string pairs",
                ))
        return
    if not stripped.endswith("}"):
        raise ValueError("Unterminated inline table")

    inner = stripped[1:-1].strip()
    if not inner:
        return
    for item in split_top_level_commas(inner):
        item_stripped = item.strip()
        item_split = split_unquoted_first(item_stripped, "=")
        if item_split is None:
            if prefix_path[:3] == REDIRECT_SECTION:
                invalid_entries.append(
                    InvalidRedirectEntry(item_stripped,
                                         'Only one "=" expected'))
            continue
        sub_lhs, sub_rhs = item_split
        sub_rhs_stripped = sub_rhs.strip()
        full_path = prefix_path + parse_toml_key_path(sub_lhs.strip())
        if full_path == REDIRECT_SECTION:
            extract_inline_table_redirects(
                full_path,
                sub_rhs_stripped,
                item_stripped,
                entries,
                invalid_entries,
            )
        elif (len(full_path) < len(REDIRECT_SECTION)
              and REDIRECT_SECTION[:len(full_path)] == full_path):
            if sub_rhs_stripped.startswith("{"):
                extract_inline_table_redirects(
                    full_path,
                    sub_rhs_stripped,
                    item_stripped,
                    entries,
                    invalid_entries,
                )
        elif full_path[:3] == REDIRECT_SECTION:
            if len(full_path) != 4:
                invalid_entries.append(
                    InvalidRedirectEntry(
                        item_stripped,
                        "Redirect target must be a string",
                    ))
                continue
            try:
                target = parse_toml_string_exact(sub_rhs_stripped)
            except ValueError as err:
                invalid_entries.append(
                    InvalidRedirectEntry(item_stripped, str(err)))
                continue
            entries.append(
                (full_path[3], target, f'"{full_path[3]}" = "{target}"'))


def extract_redirects_fallback(toml_text):
    """Fallback TOML redirect extractor for Python < 3.11."""
    entries = []
    invalid_entries = []
    current_section = []
    bracket_depth = 0
    multiline_quote = None

    raw_lines = toml_text.split("\n")
    last_idx = len(raw_lines) - 1
    for idx, raw_line in enumerate(raw_lines):
        if idx < last_idx and raw_line.endswith("\r"):
            raw_line = raw_line[:-1]
        if "\r" in raw_line:
            raise ValueError("Bare carriage return is not allowed in TOML")
        no_comment, multiline_quote = scan_toml_line(raw_line, multiline_quote)
        stripped = no_comment.strip()
        if not stripped:
            continue

        if bracket_depth > 0:
            bracket_depth = update_bracket_depth(stripped, bracket_depth)
            continue

        if stripped.startswith("["):
            if stripped.startswith("[[") and stripped.endswith("]]"):
                header_body = stripped[2:-2].strip()
            elif stripped.endswith("]"):
                header_body = stripped[1:-1].strip()
            else:
                raise ValueError(
                    f"Malformed TOML table header: {raw_line.strip()}")
            current_section = parse_toml_key_path(header_body)
            if (len(current_section) > 3
                    and current_section[:3] == REDIRECT_SECTION):
                invalid_entries.append(
                    InvalidRedirectEntry(
                        raw_line.strip(),
                        "Nested tables are not allowed under [output.html.redirect]",
                    ))
            continue

        split_res = split_unquoted_first(stripped, "=")
        if split_res is None:
            if current_section[:3] == REDIRECT_SECTION:
                invalid_entries.append(
                    InvalidRedirectEntry(raw_line.strip(),
                                         'Only one "=" expected'))
            continue

        lhs, rhs = split_res
        rhs_stripped = rhs.strip()
        key_path = current_section + parse_toml_key_path(lhs.strip())

        if key_path == REDIRECT_SECTION:
            extract_inline_table_redirects(key_path, rhs_stripped, raw_line,
                                           entries, invalid_entries)
            continue

        if (len(key_path) < len(REDIRECT_SECTION)
                and REDIRECT_SECTION[:len(key_path)] == key_path
                and rhs_stripped.startswith("{")):
            extract_inline_table_redirects(key_path, rhs_stripped, raw_line,
                                           entries, invalid_entries)
            continue

        if len(key_path) >= 4 and key_path[:3] == REDIRECT_SECTION:
            if len(key_path) != 4:
                invalid_entries.append(
                    InvalidRedirectEntry(
                        raw_line.strip(),
                        "Redirect target must be a string",
                    ))
                continue
            try:
                target = parse_toml_string_exact(rhs_stripped)
            except ValueError as err:
                invalid_entries.append(
                    InvalidRedirectEntry(raw_line.strip(), str(err)))
                continue
            entries.append(
                (key_path[3], target, f'"{key_path[3]}" = "{target}"'))
            continue

        bracket_depth = update_bracket_depth(rhs_stripped, bracket_depth)

    if multiline_quote is not None:
        raise ValueError("Unterminated multiline TOML string")
    if bracket_depth != 0:
        raise ValueError("Unterminated TOML array")

    return entries, invalid_entries


def extract_redirects_from_toml(toml_text):
    """Extract all [output.html.redirect] entries from book.toml."""
    if tomllib is not None:
        data = tomllib.loads(toml_text)
        output = data.get("output")
        if not isinstance(output, dict):
            return [], []
        html = output.get("html")
        if not isinstance(html, dict):
            return [], []
        redirect_table = html.get("redirect")
        if redirect_table is None:
            return [], []
        if not isinstance(redirect_table, dict):
            return [], [
                InvalidRedirectEntry(
                    "[output.html.redirect]",
                    "Redirect configuration must be a table",
                )
            ]
        entries = []
        invalid_entries = []
        for source, target in redirect_table.items():
            if not isinstance(target, str):
                invalid_entries.append(
                    InvalidRedirectEntry(
                        f'"{source}" = {target!r}',
                        "Redirect target must be a string",
                    ))
                continue
            entries.append((source, target, f'"{source}" = "{target}"'))
        return entries, invalid_entries
    return extract_redirects_fallback(toml_text)


def read_book_toml_lines(book_toml_path, max_bytes=MAX_BOOK_TOML_BYTES):
    if os.path.islink(book_toml_path):
        raise ValueError(f"Refusing to follow symlinked {book_toml_path}")
    st = os.lstat(book_toml_path)
    if not stat.S_ISREG(st.st_mode):
        raise ValueError(f"{book_toml_path} is not a regular file")
    if st.st_size > max_bytes:
        raise ValueError(
            f"{book_toml_path} exceeds maximum size of {max_bytes} bytes")
    lines = []
    total_bytes = 0
    with open(book_toml_path, "r", encoding="utf-8", newline="") as f:
        for line in f:
            total_bytes += len(line.encode("utf-8"))
            if total_bytes > max_bytes:
                raise ValueError(
                    f"{book_toml_path} exceeds maximum size of {max_bytes} bytes"
                )
            lines.append(line)
    return lines


def main():
    if len(sys.argv) != 3:
        print(
            "Usage: check-redirects.py <root directory of the repository> <commit to compare (e.g. origin/main)>"
        )
        sys.exit(1)

    repo_root = sys.argv[1]
    commit = sys.argv[2]

    if not os.path.isdir(repo_root):
        print(f"Error: {repo_root} is not a directory")
        sys.exit(1)

    if (not commit or commit.startswith("-") or any(
            ord(ch) < 0x20 or ord(ch) == 0x7F or ch.isspace()
            for ch in commit)):
        print(f"Error: invalid commit ref {commit!r}")
        sys.exit(1)

    # Change to repo root to run git commands and find book.toml
    os.chdir(repo_root)

    # Get deleted .md files under src/
    try:
        diff_res = subprocess.run(
            [
                "git", "diff", "--diff-filter=D", "--name-only", "-z", commit,
                "--"
            ],
            shell=False,
            check=True,
            stdout=subprocess.PIPE,
        )
    except subprocess.CalledProcessError as e:
        print(f"Error running git diff: {e}")
        sys.exit(1)

    deleted_files = [
        f for f in os.fsdecode(diff_res.stdout).split("\0")
        if f.startswith("src/") and f.endswith(".md")
    ]

    # Read book.toml and extract redirects
    book_toml_path = "book.toml"
    if not os.path.lexists(book_toml_path):
        print(f"Error: {book_toml_path} not found in {repo_root}")
        sys.exit(1)

    try:
        lines = read_book_toml_lines(book_toml_path)
        redirect_entries, invalid_redirect_entries = extract_redirects_from_toml(
            "".join(lines))
    except (OSError, ValueError) as e:
        print(f"Error reading {book_toml_path}: {e}")
        sys.exit(1)

    redirects = {}
    for redirect_source, redirect_target, line in redirect_entries:
        _, redirect_source_extension = os.path.splitext(redirect_source)
        _, redirect_target_extension = os.path.splitext(redirect_target)

        if (redirect_source_extension not in ALLOWED_REDIRECT_EXTENSIONS or
                redirect_target_extension not in ALLOWED_REDIRECT_EXTENSIONS):
            invalid_redirect_entries.append(
                InvalidRedirectEntry(
                    line,
                    INVALID_FILE_EXTENSION_ERROR,
                ))
            continue

        redirect_target_md = html_redirect_target_to_md(
            redirect_source, redirect_target)
        if redirect_target_md is None:
            invalid_redirect_entries.append(
                InvalidRedirectEntry(
                    line,
                    f"{redirect_source} -> {redirect_target}: redirect escapes src/",
                ))
            continue
        if not os.path.exists(redirect_target_md):
            invalid_redirect_entries.append(
                InvalidRedirectEntry(
                    line,
                    f"{redirect_source} -> {redirect_target}: could not find {redirect_target_md}"
                ))
            continue

        redirects[redirect_source] = redirect_target

    missing_redirects = []
    for md_file in deleted_files:
        # Swap .md with .html and remove src/ prefix if it's relative to site root
        # Usually redirects in book.toml for mdbook are relative to the output root.
        # If the file is src/foo/bar.md, it becomes foo/bar.html in the output.
        html_file = md_to_html_redirect_source(md_file)
        if html_file not in redirects:
            missing_redirects.append(md_file)

    if invalid_redirect_entries:
        print("The following redirect entries in book.toml are invalid:")

        for invalid_redirect_entry in invalid_redirect_entries:
            print(invalid_redirect_entry)

        print()

    if missing_redirects:
        print(
            "The following deleted files are missing a redirect entry in book.toml:"
        )
        for f in missing_redirects:
            print(f)

    ret = 1 if invalid_redirect_entries or missing_redirects else 0
    sys.exit(ret)


if __name__ == "__main__":
    main()
