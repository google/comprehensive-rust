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
"""Unit and regression tests for check-msgid-changes.py."""

import importlib.util
import os
import pathlib
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

SCRIPT_PATH = (pathlib.Path(__file__).resolve().parent /
               "check-msgid-changes.py")


def load_module():
    spec = importlib.util.spec_from_file_location(
        "check_msgid_changes",
        SCRIPT_PATH,
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CheckMsgidChangesTests(unittest.TestCase):

    def run_git(self, cwd, *args):
        subprocess.run(
            ["git", *args],
            cwd=cwd,
            shell=False,
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

    def init_repo(self, cwd):
        self.run_git(cwd, "init")
        self.run_git(cwd, "config", "user.email", "test@example.com")
        self.run_git(cwd, "config", "user.name", "Test")

    def run_script(self, cwd):
        return subprocess.run(
            [sys.executable, str(SCRIPT_PATH)],
            cwd=cwd,
            shell=False,
            capture_output=True,
            text=True,
        )

    def test_invokes_subprocess_run_with_shell_false_and_list_args(self):
        module = load_module()
        with tempfile.TemporaryDirectory() as tmp:
            po_path = pathlib.Path(tmp) / "po.po"
            po_path.write_text('msgid "hi"\nmsgstr "bye"\n', encoding="utf-8")
            calls = []

            def fake_run(cmd, **kwargs):
                calls.append((cmd, kwargs))
                if "--name-only" in cmd:
                    return subprocess.CompletedProcess(
                        cmd,
                        0,
                        stdout=os.fsencode("po.po\0"),
                    )
                if "--unified=0" in cmd:
                    return subprocess.CompletedProcess(cmd, 0, stdout="")
                return subprocess.CompletedProcess(
                    cmd,
                    0,
                    stdout='11111111 (Test 1) msgid "hi"\n'
                    '00000000 (Not Committed Yet 2) msgstr "bye"\n',
                )

            with mock.patch.object(module.os, "getcwd", return_value=tmp):
                with mock.patch.object(module.subprocess,
                                       "run",
                                       side_effect=fake_run):
                    self.assertEqual(module.main(), 0)

            self.assertEqual(len(calls), 3)
            for cmd, kwargs in calls:
                self.assertIsInstance(cmd, list)
                self.assertIs(kwargs.get("shell"), False)

    def test_rejects_msgid_change_without_executing_shell_metacharacters(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            (tmp_path / "po").mkdir()

            marker = tmp_path / "injected"
            evil_rel = "po/$(touch injected);`touch injected`.po"
            evil_file = tmp_path / evil_rel
            evil_file.write_text(
                'msgid "hello"\nmsgstr "world"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", evil_rel)
            self.run_git(tmp, "commit", "-m", "initial")

            evil_file.write_text(
                'msgid "hello"\nmsgstr "updated"\n',
                encoding="utf-8",
            )
            ok_res = self.run_script(tmp)
            self.assertEqual(ok_res.returncode, 0)
            self.assertFalse(marker.exists())

            evil_file.write_text(
                'msgid "hello_changed"\nmsgstr "updated"\n',
                encoding="utf-8",
            )
            fail_res = self.run_script(tmp)
            self.assertEqual(fail_res.returncode, 1)
            self.assertIn("Changed msgid in file", fail_res.stdout)
            self.assertFalse(marker.exists())

    def test_skips_msgid_check_when_pot_creation_date_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "ko.po"
            po_file.write_text(
                '"POT-Creation-Date: 2026-01-01\\n"\n'
                'msgid "old"\nmsgstr "val"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "initial")

            po_file.write_text(
                '"POT-Creation-Date: 2026-02-01\\n"\n'
                'msgid "new"\nmsgstr "val"\n',
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 0)
            self.assertIn("skipping msgid check", res.stdout)

    def test_handles_leading_dash_and_deleted_po_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            dash_file = tmp_path / "-dash.po"
            dash_file.write_text(
                'msgid "hello"\nmsgstr "world"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", "-dash.po")
            self.run_git(tmp, "commit", "-m", "initial")

            dash_file.write_text(
                'msgid "hello"\nmsgstr "world2"\n',
                encoding="utf-8",
            )
            self.assertEqual(self.run_script(tmp).returncode, 0)

            dash_file.unlink()
            deleted_res = self.run_script(tmp)
            self.assertEqual(deleted_res.returncode, 0, deleted_res.stderr)

    def test_preserves_line_numbers_with_separators_and_raw_bytes(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)

            sep_file = tmp_path / "sep.po"
            sep_file.write_text(
                'msgid "first"\nmsgstr "a\u2028b"\n'
                'msgid "second"\nmsgstr "orig"\n',
                encoding="utf-8",
            )
            raw_file = tmp_path / "raw.po"
            raw_file.write_bytes(b'# raw \xff\nmsgid "ok"\nmsgstr "v1"\n', )
            self.run_git(tmp, "add", "--", "sep.po", "raw.po")
            self.run_git(tmp, "commit", "-m", "initial")

            raw_file.write_bytes(b'# raw \xff\nmsgid "ok"\nmsgstr "v2"\n', )
            self.assertEqual(self.run_script(tmp).returncode, 0)

            sep_file.write_text(
                'msgid "first"\nmsgstr "a\u2028b"\n'
                'msgid "second_changed"\nmsgstr "orig"\n',
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 1)
            self.assertIn("sep.po:3", res.stdout)

    def test_rejects_pot_creation_date_spoofing_outside_header(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "ko.po"
            po_file.write_text(
                'msgid ""\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                'msgid "old"\n'
                'msgstr "val"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "initial")

            # Spoofing POT-Creation-Date in a comment or msgstr must not bypass msgid check.
            po_file.write_text(
                'msgid ""\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                '# "POT-Creation-Date: 2026-02-01\\n"\n'
                'msgid "tampered"\n'
                'msgstr "POT-Creation-Date: 2026-02-01\\n"\n',
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 1)
            self.assertIn("Changed msgid in file ko.po:6", res.stdout)

    def test_rejects_symlink_traversal_and_oversized_po_files(self):
        module = load_module()
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp) / "repo"
            outside = pathlib.Path(tmp) / "outside.po"
            (root / "po").mkdir(parents=True)
            outside.write_text('msgid "x"\nmsgstr "y"\n', encoding="utf-8")
            (root / "po" / "ok.po").write_text('msgid "x"\nmsgstr "y"\n',
                                               encoding="utf-8")
            (root / "po" / "big.po").write_text("a" * 200, encoding="utf-8")

            bad_paths = ["../outside.po", str(outside), "po/./ok.po"]
            try:
                os.symlink(outside, root / "po" / "link.po")
            except OSError as err:
                if os.name != "nt" or getattr(err, "winerror", None) != 1314:
                    raise
            else:
                bad_paths.append("po/link.po")

            for bad in bad_paths:
                with self.assertRaises(ValueError):
                    module.resolve_safe_po_path(str(root), bad)

            with self.assertRaises(ValueError):
                module.resolve_safe_po_path(str(root),
                                            "po/big.po",
                                            max_bytes=64)

    def test_handles_malformed_po_without_bleeding_msgid_state(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "malformed.po"
            po_file.write_text(
                'msgid "unterminated"\n'
                '\n'
                '# translator note\n'
                'msgid "next"\n'
                'msgstr "orig"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", "malformed.po")
            self.run_git(tmp, "commit", "-m", "initial")

            # Editing only the comment after an unterminated msgid must not
            # misreport the comment as a changed msgid.
            po_file.write_text(
                'msgid "unterminated"\n'
                '\n'
                '# translator note updated\n'
                'msgid "next"\n'
                'msgstr "orig"\n',
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)

    def test_rejects_pot_creation_date_spoofing_in_multiline_entry(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "ko.po"
            po_file.write_text(
                'msgid ""\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                'msgid ""\n'
                '"First multiline entry\\n"\n'
                'msgstr ""\n'
                '"original\\n"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "initial")

            # Spoofing POT-Creation-Date in a multiline message's msgstr after
            # the header must not bypass msgid tampering detection.
            po_file.write_text(
                'msgid ""\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                'msgid ""\n'
                '"Tampered multiline entry\\n"\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-02-01\\n"\n',
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 1)
            self.assertIn("Changed msgid in file ko.po:6", res.stdout)

    def test_rejects_pot_creation_date_spoofing_in_msgid_or_msgctxt(self):
        module = load_module()
        # Non-empty continuation under msgid "" is not a header entry.
        self.assertEqual(
            module.find_header_end_line([
                'msgid ""\n',
                '"POT-Creation-Date: 2026-02-01\\n"\n',
                'msgstr ""\n',
            ]),
            0,
        )
        # msgctxt before msgid "" ends the header region before msgctxt.
        self.assertEqual(
            module.find_header_end_line([
                'msgctxt "menu"\n',
                'msgid ""\n',
                'msgstr ""\n',
                '"POT-Creation-Date: 2026-02-01\\n"\n',
            ]),
            0,
        )

    def test_detects_msgid_change_despite_bare_cr_in_blame_and_diff(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "ko.po"
            po_file.write_bytes(
                b'msgid ""\n'
                b'msgstr ""\n'
                b'"POT-Creation-Date: 2026-01-01\\n"\n\n'
                b'# note\rcont\n'
                b'msgid "orig"\n'
                b'msgstr "val"\n', )
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "initial")

            # Bare CR before a modified msgid must not shift git blame lines.
            po_file.write_bytes(
                b'msgid ""\n'
                b'msgstr ""\n'
                b'"POT-Creation-Date: 2026-01-01\\n"\n\n'
                b'# note\rcont\n'
                b'msgid "tampered"\n'
                b'msgstr "val"\n', )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
            self.assertIn("Changed msgid in file ko.po:6", res.stdout)

            # Bare CR inside a modified header comment must not split into a
            # forged +"POT-Creation-Date:..." diff line.
            po_file.write_bytes(
                b'# comment\n'
                b'msgid ""\n'
                b'msgstr ""\n'
                b'"POT-Creation-Date: 2026-01-01\\n"\n\n'
                b'msgid "orig"\n'
                b'msgstr "val"\n', )
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "reset")

            po_file.write_bytes(
                b'# comment\r+"POT-Creation-Date: 2026-02-01\\n"\n'
                b'msgid ""\n'
                b'msgstr ""\n'
                b'"POT-Creation-Date: 2026-01-01\\n"\n\n'
                b'msgid "tampered"\n'
                b'msgstr "val"\n', )
            res_diff = self.run_script(tmp)
            self.assertEqual(res_diff.returncode, 1,
                             res_diff.stdout + res_diff.stderr)
            self.assertIn("Changed msgid in file ko.po:6", res_diff.stdout)

    def test_rejects_pot_creation_date_spoofing_before_header_msgid(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "ko.po"
            po_file.write_text(
                '# header comment\n'
                'msgid ""\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                'msgid "orig"\n'
                'msgstr "val"\n',
                encoding="utf-8",
            )
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "initial")

            po_file.write_text(
                '# header comment\n'
                '"POT-Creation-Date: 2026-02-01\\n"\n'
                'msgid ""\n'
                'msgstr ""\n'
                '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                'msgid "tampered"\n'
                'msgstr "val"\n',
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
            self.assertIn("Changed msgid in file ko.po:7", res.stdout)

    def test_pot_creation_date_regex_valid_whitespace_and_no_redos(self):
        module = load_module()
        regex = module.POT_CREATION_DATE_ADD_RE

        for valid in [
                '+"POT-Creation-Date: 2026-01-01\\n"',
                '+"POT-Creation-Date: 2026-01-01 12:34+0000\\n"\r',
                '+"POT-Creation-Date:2026-01-01\\n"  ',
                '+"POT-Creation-Date:\t2026-01-01\\n"',
        ]:
            self.assertIsNotNone(regex.match(valid), f"should match {valid!r}")

        for invalid in [
                '+"POT-Creation-Date:\\n"',
                '+"POT-Creation-Date:   \\n"',
                '+"POT-Creation-Date:\t \t\\n"',
                '+"POT-Creation-Date: 2026-01-01"',
        ]:
            self.assertIsNone(regex.match(invalid),
                              f"should reject {invalid!r}")

        payload = '+"POT-Creation-Date:' + (" " * 100_000) + "!"
        start = time.monotonic()
        match = regex.match(payload)
        elapsed = time.monotonic() - start
        self.assertIsNone(match)
        self.assertLess(elapsed, 0.1)

    def test_rejects_deleted_msgid_continuation_and_stanza_allows_msgstr_deletion(
        self, ):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = pathlib.Path(tmp)
            self.init_repo(tmp)
            po_file = tmp_path / "ko.po"
            base_content = ('msgid ""\n'
                            'msgstr ""\n'
                            '"POT-Creation-Date: 2026-01-01\\n"\n\n'
                            'msgid ""\n'
                            '"first line "\n'
                            '"second line"\n'
                            'msgstr ""\n'
                            '"trans line 1 "\n'
                            '"trans line 2"\n\n'
                            'msgid "one item"\n'
                            'msgid_plural ""\n'
                            '"many "\n'
                            '"items"\n'
                            'msgstr[0] "one"\n'
                            'msgstr[1] "many"\n\n'
                            'msgid "removable"\n'
                            'msgstr "removable_tr"\n')
            po_file.write_text(base_content, encoding="utf-8")
            self.run_git(tmp, "add", "--", "ko.po")
            self.run_git(tmp, "commit", "-m", "initial")

            # Deleting a continuation line from a multi-line msgid must fail.
            po_file.write_text(
                base_content.replace('"second line"\n', ""),
                encoding="utf-8",
            )
            res = self.run_script(tmp)
            self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
            self.assertIn("Changed msgid in file ko.po:7", res.stdout)

            # Deleting a msgid_plural continuation line must fail.
            po_file.write_text(
                base_content.replace('"items"\n', ""),
                encoding="utf-8",
            )
            res_plural = self.run_script(tmp)
            self.assertEqual(res_plural.returncode, 1,
                             res_plural.stdout + res_plural.stderr)
            self.assertIn("Changed msgid in file ko.po:15", res_plural.stdout)

            # Deleting an entire msgid/msgstr stanza must fail.
            po_file.write_text(
                base_content.replace(
                    '\nmsgid "removable"\nmsgstr "removable_tr"\n', "\n"),
                encoding="utf-8",
            )
            res_stanza = self.run_script(tmp)
            self.assertEqual(res_stanza.returncode, 1,
                             res_stanza.stdout + res_stanza.stderr)
            self.assertIn("Changed msgid in file ko.po:19", res_stanza.stdout)

            # Deleting a msgstr continuation line must still be allowed.
            po_file.write_text(
                base_content.replace('"trans line 2"\n', ""),
                encoding="utf-8",
            )
            res_msgstr = self.run_script(tmp)
            self.assertEqual(res_msgstr.returncode, 0,
                             res_msgstr.stdout + res_msgstr.stderr)


if __name__ == "__main__":
    unittest.main()
