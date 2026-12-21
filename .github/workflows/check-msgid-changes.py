# Copyright 2023 Google LLC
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
"""Find changed msgid fields without a change in POT-Creation-Date.

When following the instructions in
https://github.com/google/comprehensive-rust/blob/main/TRANSLATIONS.md,
one of two things should happen:

- The `msgid` fields change because `msgmerge --update` was used. This
  will also update the POT-Creation-Date field since a new timestamp
  is merged in from the messages.pot file.

- Translations are added or updated. This should not change the
  `msgid` fields: only the `msgstr` fields should change. If the PO
  editor being used inadvertently changes the wrapping of both `msgid`
  and `msgstr` fields, then `dprint fmt` can be used to normalize them
  all.

The code here detects if both of these happen at the same time: if one
or more `msgid` fields changed without a corresponding change to the
POT-Creation-Date field. If this happens, the translator should fix it
by running:

  dprint fmt

Commit and push to the branch again.
"""

import io
import os
import re
import stat
import subprocess
import sys

MAX_PO_FILE_BYTES = 32 * 1024 * 1024

HUNK_HEADER_RE = re.compile(r"^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@")
POT_CREATION_DATE_ADD_RE = re.compile(
    r'^\+"POT-Creation-Date:[ \t]*[^ \t"\\\r\n][^"\\\r\n]*\\n"[ \t]*\r?$')
MSGID_START_RE = re.compile(r"^msgid(?:_plural)?(?:[ \t]|$)")
EMPTY_MSGID_RE = re.compile(r'^msgid[ \t]+""[ \t]*\r?$')
EMPTY_QUOTED_LINE_RE = re.compile(r'^""[ \t]*\r?$')
HEADER_MSGSTR_RE = re.compile(r'^msgstr[ \t]+"')
MSGSTR_START_RE = re.compile(r"^msgstr(?:\[\d+\])?(?:[ \t]|$)")
MSGCTXT_START_RE = re.compile(r"^msgctxt(?:[ \t]|$)")


def resolve_safe_po_path(repo_root, filename, max_bytes=MAX_PO_FILE_BYTES):
    """Validate that `filename` is a regular, non-symlink file within `repo_root`."""
    if (not filename or "\0" in filename or "\\" in filename
            or os.path.isabs(filename) or filename.startswith("/")):
        raise ValueError(f"Unsafe .po path: {filename!r}")

    parts = filename.split("/")
    if any(part in ("", ".", "..") for part in parts):
        raise ValueError(f"Unsafe .po path component: {filename!r}")

    root_real = os.path.realpath(repo_root)
    current = root_real
    for part in parts:
        current = os.path.join(current, part)
        if os.path.islink(current):
            raise ValueError(
                f"Refusing to follow symlink in .po path: {filename!r}")

    st = os.lstat(current)
    if not stat.S_ISREG(st.st_mode):
        raise ValueError(
            f"Refusing to read non-regular .po file: {filename!r}")
    if st.st_size > max_bytes:
        raise ValueError(
            f".po file {filename!r} exceeds maximum size of {max_bytes} bytes")

    resolved = os.path.realpath(current)
    if not (resolved == root_real or resolved.startswith(root_real + os.sep)):
        raise ValueError(f".po path escapes repository root: {filename!r}")
    return current


def read_po_lines_bounded(path, max_bytes=MAX_PO_FILE_BYTES):
    """Read a .po file line-by-line preserving LF boundaries and size limits."""
    lines = []
    total_bytes = 0
    with open(
            path,
            "r",
            encoding="utf-8",
            errors="surrogateescape",
            newline="\n",
    ) as f:
        while True:
            line = f.readline()
            if not line:
                break
            total_bytes += len(line.encode("utf-8", errors="surrogateescape"))
            if total_bytes > max_bytes:
                raise ValueError(
                    f".po file {path!r} exceeds maximum size of {max_bytes} bytes"
                )
            lines.append(line)
    return lines


def decode_git_output(raw):
    """Decode raw git stdout without Python universal-newline CR splitting."""
    if isinstance(raw, bytes):
        return raw.decode("utf-8", errors="surrogateescape")
    return raw


def split_po_lines_lf(text):
    """Split text strictly on LF without splitting on CR or Unicode separators."""
    return list(io.StringIO(text, newline="\n"))


def read_base_po_lines_bounded(filename, max_bytes=MAX_PO_FILE_BYTES):
    """Read the index copy of `filename` bounded by `max_bytes`."""
    cmd = ["git", "show", f":0:{filename}"]
    proc = subprocess.Popen(
        cmd,
        shell=False,
        stdout=subprocess.PIPE,
    )
    chunks = []
    total_bytes = 0
    try:
        while True:
            chunk = proc.stdout.read(65536)
            if not chunk:
                break
            total_bytes += len(chunk)
            if total_bytes > max_bytes:
                proc.kill()
                proc.wait()
                raise ValueError(
                    f"Base .po file {filename!r} exceeds maximum size of {max_bytes} bytes"
                )
            chunks.append(chunk)
    finally:
        proc.stdout.close()
    returncode = proc.wait()
    if returncode != 0:
        raise subprocess.CalledProcessError(returncode, cmd)
    return split_po_lines_lf(decode_git_output(b"".join(chunks)))


def find_header_msgstr_range(po_lines):
    """Return (start_line, end_line) for the PO header msgstr block."""
    state = "before_header"
    header_msgstr_line = None
    for idx, line in enumerate(po_lines, start=1):
        stripped = line.lstrip(" \t")
        if state == "before_header":
            if EMPTY_MSGID_RE.match(stripped):
                state = "in_header_msgid"
            elif MSGID_START_RE.match(stripped) or MSGCTXT_START_RE.match(
                    stripped):
                return 1, idx - 1
        elif state == "in_header_msgid":
            if HEADER_MSGSTR_RE.match(stripped):
                state = "in_header_msgstr"
                header_msgstr_line = idx
            elif EMPTY_QUOTED_LINE_RE.match(stripped):
                continue
            else:
                return 1, 0
        else:
            if stripped.startswith('"'):
                continue
            return header_msgstr_line, idx - 1
    if state == "in_header_msgid":
        return 1, 0
    if state == "in_header_msgstr":
        return header_msgstr_line, len(po_lines)
    return 1, len(po_lines)


def find_header_end_line(po_lines):
    """Return the last 1-based line number belonging to the PO header block."""
    _, end_line = find_header_msgstr_range(po_lines)
    return end_line


def has_header_pot_creation_date_change(diff_stdout,
                                        header_end_line,
                                        header_start_line=1):
    """Return True only if POT-Creation-Date changed inside the PO header block."""
    new_line = None
    for raw_line in split_po_lines_lf(diff_stdout):
        line = raw_line.rstrip("\n")
        hunk = HUNK_HEADER_RE.match(line)
        if hunk:
            new_line = int(hunk.group(3))
            continue
        if new_line is None:
            continue
        if line.startswith("+++ ") or line.startswith("--- "):
            continue
        if line.startswith("+"):
            if (header_start_line <= new_line <= header_end_line
                    and POT_CREATION_DATE_ADD_RE.match(line)):
                return True
            new_line += 1
        elif line.startswith("-"):
            continue
        elif line.startswith(" "):
            new_line += 1
    return False


def extract_deleted_line_numbers(diff_stdout):
    """Return 1-based old-file line numbers deleted in a unified diff."""
    deleted_lines = set()
    old_line = None
    old_remaining = 0
    for raw_line in split_po_lines_lf(diff_stdout):
        line = raw_line.rstrip("\n")
        hunk = HUNK_HEADER_RE.match(line)
        if hunk:
            old_line = int(hunk.group(1))
            old_remaining = 1 if hunk.group(2) is None else int(hunk.group(2))
            continue
        if old_line is None or old_remaining <= 0:
            continue
        if line.startswith("\\"):
            continue
        if line.startswith("-"):
            deleted_lines.add(old_line)
            old_line += 1
            old_remaining -= 1
        elif line.startswith(" "):
            old_line += 1
            old_remaining -= 1
    return deleted_lines


def find_msgid_lines(po_lines):
    """Return the set of 1-based line numbers in msgid/msgid_plural blocks."""
    msgid_lines = set()
    saw_msgid = False
    for line_number, line in enumerate(po_lines, start=1):
        stripped = line.lstrip(" \t")
        if MSGID_START_RE.match(stripped):
            saw_msgid = True
        elif (MSGSTR_START_RE.match(stripped)
              or MSGCTXT_START_RE.match(stripped) or stripped.startswith("#")
              or stripped.strip() == ""):
            saw_msgid = False
        elif not stripped.startswith('"'):
            saw_msgid = False

        if saw_msgid:
            msgid_lines.add(line_number)
    return msgid_lines


def main():
    # TODO: move the `git reset` from the action code to here. Infact, we
    # should be able to determine this with read-only operations.

    # TODO: use Git plumbing commands instead of porcelain, see
    # https://mirrors.edge.kernel.org/pub/software/scm/git/docs/git.html.
    repo_root = os.getcwd()
    diff_names = subprocess.run(
        ["git", "diff", "--name-only", "--diff-filter=d", "-z"],
        shell=False,
        check=True,
        stdout=subprocess.PIPE,
    )
    for filename in os.fsdecode(diff_names.stdout).split("\0"):
        if not filename.endswith(".po"):
            continue

        try:
            safe_path = resolve_safe_po_path(repo_root, filename)
            po_lines = read_po_lines_bounded(safe_path)
        except (OSError, ValueError) as err:
            print(f"Error inspecting {filename}: {err}")
            return 1

        header_start_line, header_end_line = find_header_msgstr_range(po_lines)

        # If POT-Creation-Date in the PO header has changed, then we assume
        # that the commit is the result of `msgmerge --update`. It is expected
        # that the `msgid` fields change when `msgmerge` is run, so there is
        # nothing to check.
        diff_content = subprocess.run(
            ["git", "diff", "--unified=0", "--", filename],
            shell=False,
            check=True,
            stdout=subprocess.PIPE,
        )
        diff_text = decode_git_output(diff_content.stdout)
        if has_header_pot_creation_date_change(
                diff_text,
                header_end_line,
                header_start_line=header_start_line,
        ):
            print(
                f"Assuming {filename} was changed automatically, skipping msgid check"
            )
            continue

        blame = subprocess.run(
            ["git", "blame", "--", filename],
            shell=False,
            check=True,
            stdout=subprocess.PIPE,
        )
        changed_lines = {
            i + 1
            for i, line in enumerate(
                split_po_lines_lf(decode_git_output(blame.stdout)))
            if line.startswith("00000000")
        }

        # Look for a changed line within a `msgid` / `msgid_plural` block.
        changed_msgid_lines = sorted(
            find_msgid_lines(po_lines) & changed_lines)
        if changed_msgid_lines:
            print(
                f"Changed msgid in file {filename}:{changed_msgid_lines[0]}!")
            print(
                "Please read https://github.com/google/comprehensive-rust/blob/main/TRANSLATIONS.md#creating-and-updating-translations."
            )
            return 1

        # Also check whether any deleted old-file lines belonged to a
        # `msgid` / `msgid_plural` block in the index base revision.
        deleted_lines = extract_deleted_line_numbers(diff_text)
        if deleted_lines:
            try:
                base_po_lines = read_base_po_lines_bounded(filename)
            except (OSError, ValueError, subprocess.CalledProcessError) as err:
                print(f"Error inspecting base {filename}: {err}")
                return 1
            deleted_msgid_lines = sorted(
                find_msgid_lines(base_po_lines) & deleted_lines)
            if deleted_msgid_lines:
                print(
                    f"Changed msgid in file {filename}:{deleted_msgid_lines[0]} (deleted)!"
                )
                print(
                    "Please read https://github.com/google/comprehensive-rust/blob/main/TRANSLATIONS.md#creating-and-updating-translations."
                )
                return 1

    return 0


if __name__ == "__main__":
    sys.exit(main())
