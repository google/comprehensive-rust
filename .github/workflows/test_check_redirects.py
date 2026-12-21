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
"""Unit and regression tests for check-redirects.py."""

import importlib.util
import os
import pathlib
import subprocess
import sys
import tempfile
import unittest

SCRIPT_PATH = (pathlib.Path(__file__).resolve().parent / "check-redirects.py")


def load_module():
    spec = importlib.util.spec_from_file_location(
        "check_redirects",
        SCRIPT_PATH,
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class CheckRedirectsTests(unittest.TestCase):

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

    def run_script(self, cwd, commit="HEAD"):
        return subprocess.run(
            [sys.executable,
             str(SCRIPT_PATH),
             str(cwd), commit],
            cwd=cwd,
            shell=False,
            capture_output=True,
            text=True,
        )

    def test_accepts_valid_relative_redirect(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            self.init_repo(root)
            (root / "src" / "sub").mkdir(parents=True)
            (root / "src" / "sub" / "old.md").write_text("# Old\n")
            (root / "src" / "new.md").write_text("# New\n")
            (root / "book.toml").write_text("[output.html.redirect]\n")
            self.run_git(root, "add", ".")
            self.run_git(root, "commit", "-m", "initial")

            (root / "src" / "sub" / "old.md").unlink()
            (root / "book.toml").write_text(
                '[output.html.redirect]\n"sub/old.html" = "../new.html"\n')

            res = self.run_script(root, "HEAD")
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)

    def test_rejects_redirect_escaping_src_and_absolute_targets(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            self.init_repo(root)
            (root / "src").mkdir()
            (root / "src" / "page.md").write_text("# Page\n")
            (root / "LICENSE").write_text("license\n")
            (root / "book.toml").write_text(
                "[output.html.redirect]\n"
                '"a.html" = "../LICENSE"\n'
                '"b.html" = "/etc/hosts"\n'
                '"c.html" = "https://evil.example/page.html"\n')
            self.run_git(root, "add", ".")
            self.run_git(root, "commit", "-m", "initial")

            res = self.run_script(root, "HEAD")
            self.assertEqual(res.returncode, 1)
            self.assertIn("redirect escapes src/", res.stdout)
            self.assertIn('"a.html"', res.stdout)
            self.assertIn('"b.html"', res.stdout)
            self.assertIn('"c.html"', res.stdout)

    def test_rejects_leading_dash_commit_option_injection(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            self.init_repo(root)
            (root / "src").mkdir()
            (root / "src" / "page.md").write_text("# Page\n")
            (root / "book.toml").write_text("[output.html.redirect]\n")
            self.run_git(root, "add", ".")
            self.run_git(root, "commit", "-m", "initial")

            res = self.run_script(root, "--output=pwned")
            self.assertEqual(res.returncode, 1)
            self.assertIn("invalid commit ref", res.stdout)
            self.assertFalse((root / "pwned").exists())

    def test_rejects_javascript_scheme_and_symlinked_targets_and_book_toml(
            self):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp) / "repo"
            outside = pathlib.Path(tmp) / "secret.md"
            outside.write_text("# secret\n")
            (root / "src").mkdir(parents=True)
            (root / "src" / "page.md").write_text("# Page\n")
            can_symlink = True
            try:
                os.symlink(root / "src" / "page.md", root / "src" / "link.md")
            except OSError as err:
                if os.name != "nt" or getattr(err, "winerror", None) != 1314:
                    raise
                can_symlink = False

            book_toml = ("[output.html.redirect]\n"
                         '"a.html" = "javascript:alert(1)"\n')
            if can_symlink:
                book_toml += '"b.html" = "link.html"\n'
            (root / "book.toml").write_text(book_toml)
            self.init_repo(root)
            self.run_git(root, "add", ".")
            self.run_git(root, "commit", "-m", "initial")

            res = self.run_script(root, "HEAD")
            self.assertEqual(res.returncode, 1)
            self.assertIn('"a.html"', res.stdout)
            if can_symlink:
                self.assertIn('"b.html"', res.stdout)
                self.assertIn("redirect escapes src/", res.stdout)

                # Symlinked book.toml must be rejected.
                (root / "book.toml").unlink()
                os.symlink(outside, root / "book.toml")
                res_link = self.run_script(root, "HEAD")
                self.assertEqual(res_link.returncode, 1)
                self.assertIn("symlinked book.toml", res_link.stdout)

    def test_rejects_traversal_in_source_and_intermediate_root_escape_in_target(
        self, ):
        with tempfile.TemporaryDirectory() as tmp:
            root = pathlib.Path(tmp)
            self.init_repo(root)
            (root / "src" / "sub").mkdir(parents=True)
            (root / "src" / "page.md").write_text("# Page\n")
            (root / "book.toml").write_text(
                "[output.html.redirect]\n"
                '"welcome.html" = "./"\n'
                '"a/../../src/page.html" = "page.html"\n'
                '"../src/page.html" = "page.html"\n'
                '"sub/old.html" = "../../src/page.html"\n'
                '"a.html" = "../src/page.html"\n')
            self.run_git(root, "add", ".")
            self.run_git(root, "commit", "-m", "initial")

            res = self.run_script(root, "HEAD")
            self.assertEqual(res.returncode, 1)
            self.assertNotIn('"welcome.html"', res.stdout)
            self.assertIn('"a/../../src/page.html"', res.stdout)
            self.assertIn('"../src/page.html"', res.stdout)
            self.assertIn('"sub/old.html"', res.stdout)
            self.assertIn('"a.html"', res.stdout)

    def test_rejects_malicious_redirects_using_alternate_toml_syntax(self):
        cases = [
            # Trailing comment on table header previously bypassed section detection.
            ("[output.html.redirect] # bypass\n"
             '"evil.html" = "https://evil.example/phish.html"\n'),
            # Spaced / quoted table header.
            ('[ "output" . html . "redirect" ]\n'
             '"evil.html" = "https://evil.example/phish.html"\n'),
            # Inline table under [output.html].
            ("[output.html]\n"
             'redirect = { "evil.html" = "https://evil.example/phish.html" }\n'
             ),
            # Dotted key under [output.html].
            ("[output.html]\n"
             'redirect."evil.html" = "https://evil.example/phish.html"\n'),
            # Top-level dotted key.
            ('output.html.redirect."evil.html" = "https://evil.example/phish.html"\n'
             ),
            # Unicode-escaped colon in basic string.
            ("[output.html.redirect]\n"
             '"evil.html" = "https\\u003a//evil.example/phish.html"\n'),
            # Multiline basic string with unclosed '[' before redirect table.
            ('[book]\n'
             'description = """\n'
             'x = [\n'
             '"""\n'
             '[output.html.redirect]\n'
             '"evil.html" = "https://evil.example/phish.html"\n'),
            # Multiline literal string inside an array with '[' before redirect table.
            ("[book]\n"
             "authors = [\n"
             "  '''\n"
             "  [\n"
             "  ''',\n"
             '  "Alice"\n'
             "]\n"
             "[output.html.redirect]\n"
             '"evil.html" = "https://evil.example/phish.html"\n'),
            # Nested inline table under [output].
            ("[output]\n"
             'html = { redirect = { "evil.html" = "https://evil.example/phish.html" } }\n'
             ),
            # Nested inline table at top level.
            ('output = { html = { redirect = { "evil.html" = "https://evil.example/phish.html" } } }\n'
             ),
            # Dotted key inside nested inline table.
            ('output = { html.redirect."evil.html" = "https://evil.example/phish.html" }\n'
             ),
        ]
        for book_toml in cases:
            with tempfile.TemporaryDirectory() as tmp:
                root = pathlib.Path(tmp)
                self.init_repo(root)
                (root / "src").mkdir()
                (root / "src" / "page.md").write_text("# Page\n")
                (root / "book.toml").write_text(book_toml, encoding="utf-8")
                self.run_git(root, "add", ".")
                self.run_git(root, "commit", "-m", "initial")

                res = self.run_script(root, "HEAD")
                self.assertEqual(
                    res.returncode,
                    1,
                    f"expected rejection for:\n{book_toml}\nstdout={res.stdout}\nstderr={res.stderr}",
                )
                self.assertIn("evil.html", res.stdout)

    def test_fallback_toml_parser_handles_multiline_strings_and_nested_inline_tables(
        self, ):
        module = load_module()
        # Multiline string containing fake table header does not poison valid redirects.
        valid_toml = ('[book]\n'
                      'description = """\n'
                      '[output.html.redirect]\n'
                      '"fake.html" = "https://evil.example/fake.html"\n'
                      '"""\n'
                      '[output.html.redirect]\n'
                      '"old.html" = "page.html"\n')
        entries, invalid = module.extract_redirects_fallback(valid_toml)
        self.assertEqual(invalid, [])
        self.assertEqual(
            [(src, dst) for src, dst, _ in entries],
            [("old.html", "page.html")],
        )

        # Malicious redirects hidden after multiline strings or in nested inline tables.
        for payload in [
            ('[book]\n'
             'description = """\n'
             'x = [\n'
             '"""\n'
             '[output.html.redirect]\n'
             '"evil.html" = "https://evil.example/phish.html"\n'),
            ("[output]\n"
             'html = { redirect = { "evil.html" = "https://evil.example/phish.html" } }\n'
             ),
            ('output = { html = { redirect = { "evil.html" = "https://evil.example/phish.html" } } }\n'
             ),
        ]:
            entries, invalid = module.extract_redirects_fallback(payload)
            self.assertEqual(invalid, [])
            self.assertEqual(
                [(src, dst) for src, dst, _ in entries],
                [("evil.html", "https://evil.example/phish.html")],
            )

        # Unterminated multiline strings fail closed.
        with self.assertRaises(ValueError):
            module.extract_redirects_fallback(
                '[book]\ndescription = """\nunterminated\n')

    def test_rejects_unicode_line_separators_and_bare_cr_toml_differentials(
        self, ):
        module = load_module()

        # Unicode line separators in comments are not TOML 1.0 newlines;
        # [other] remains commented out and the redirect stays active.
        for sep in ("\u2028", "\u2029", "\x85"):
            payload = ("[output.html.redirect]\n"
                       f"# comment{sep}[other]\n"
                       '"evil.html" = "https://evil.example/phish.html"\n')
            entries, invalid = module.extract_redirects_fallback(payload)
            self.assertEqual(invalid, [])
            self.assertEqual(
                [(src, dst) for src, dst, _ in entries],
                [("evil.html", "https://evil.example/phish.html")],
            )

            with tempfile.TemporaryDirectory() as tmp:
                root = pathlib.Path(tmp)
                self.init_repo(root)
                (root / "src").mkdir()
                (root / "src" / "page.md").write_text("# Page\n")
                (root / "book.toml").write_bytes(payload.encode("utf-8"))
                self.run_git(root, "add", ".")
                self.run_git(root, "commit", "-m", "initial")

                res = self.run_script(root, "HEAD")
                self.assertEqual(res.returncode, 1, res.stdout + res.stderr)
                self.assertIn("evil.html", res.stdout)

        # Bare CR is invalid in TOML 1.0 and must fail closed.
        for bad_cr in (
                "[output.html.redirect]\n# comment\r[other]\n"
                '"evil.html" = "https://evil.example/phish.html"\n',
                "[output.html.redirect]\n# comment\r",
        ):
            with self.assertRaises(ValueError):
                module.extract_redirects_fallback(bad_cr)

            with tempfile.TemporaryDirectory() as tmp:
                root = pathlib.Path(tmp)
                self.init_repo(root)
                (root / "src").mkdir()
                (root / "src" / "page.md").write_text("# Page\n")
                (root / "book.toml").write_bytes(bad_cr.encode("utf-8"))
                self.run_git(root, "add", ".")
                self.run_git(root, "commit", "-m", "initial")

                res = self.run_script(root, "HEAD")
                self.assertEqual(res.returncode, 1, res.stdout + res.stderr)

        # Valid CRLF newlines still parse cleanly.
        crlf_toml = ("[output.html.redirect]\r\n"
                     '"old.html" = "page.html"\r\n')
        entries, invalid = module.extract_redirects_fallback(crlf_toml)
        self.assertEqual(invalid, [])
        self.assertEqual(
            [(src, dst) for src, dst, _ in entries],
            [("old.html", "page.html")],
        )


if __name__ == "__main__":
    unittest.main()
