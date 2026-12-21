// Copyright 2023 Google LLC
// SPDX-License-Identifier: Apache-2.0
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//      http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use std::fmt::{self, Write as _};
use std::path::{Component, Path, PathBuf, Prefix};

fn percent_encode_path_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(*byte as char);
            }
            _ => {
                let _ = write!(&mut out, "%{byte:02X}");
            }
        }
    }
    out
}

/// Sanitize a single-line Markdown/text label by replacing line breaks and tabs
/// with spaces and stripping other control characters.
pub fn sanitize_inline_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(' ');
            }
            '\n' | '\t' | '\u{0085}' | '\u{2028}' | '\u{2029}' => out.push(' '),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn escape_table_cell(cell: &str) -> String {
    let sanitized = sanitize_inline_text(cell);
    let mut escaped = String::with_capacity(sanitized.len());
    let mut backslashes = 0usize;
    for ch in sanitized.chars() {
        if ch == '\\' {
            backslashes += 1;
            escaped.push(ch);
        } else {
            if ch == '|' && backslashes.is_multiple_of(2) {
                escaped.push('\\');
            }
            backslashes = 0;
            escaped.push(ch);
        }
    }
    escaped
}

fn normalize_book_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => normalized.push(part),
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(prefix) => {
                if let Prefix::UNC(server, share)
                | Prefix::VerbatimUNC(server, share) = prefix.kind()
                {
                    for part in [server, share] {
                        if part == ".." {
                            normalized.pop();
                        } else if !part.is_empty() && part != "." {
                            normalized.push(part);
                        }
                    }
                }
            }
            Component::CurDir | Component::RootDir => {}
        }
    }
    normalized
}

/// Given a source_path for the markdown file being rendered and a source_path
/// for the target, generate a relative link.
pub fn relative_link(
    doc_path: impl AsRef<Path>,
    target_path: impl AsRef<Path>,
) -> String {
    let doc_path = normalize_book_path(doc_path.as_ref());
    let target_path = normalize_book_path(target_path.as_ref());

    let mut dotdot = -1;
    for parent in doc_path.ancestors() {
        if target_path.starts_with(parent) {
            break;
        }
        dotdot += 1;
    }

    let mut encoded_segments = Vec::new();
    for component in target_path.components() {
        if let Component::Normal(part) = component {
            encoded_segments
                .push(percent_encode_path_segment(&part.to_string_lossy()));
        }
    }
    let encoded_target = encoded_segments.join("/");

    if dotdot > 0 {
        format!("{}{}", "../".repeat(dotdot as usize), encoded_target)
    } else {
        format!("./{}", encoded_target)
    }
}

/// Represent the given duration in a human-readable way.
///
/// This will round times longer than 5 minutes to the next 5-minute interval.
pub fn duration(mut minutes: u64) -> String {
    if minutes > 5 {
        minutes = minutes.saturating_add(4);
        minutes -= minutes % 5;
    }

    let (hours, minutes) = (minutes / 60, minutes % 60);
    match (hours, minutes) {
        (0, 1) => "1 minute".into(),
        (0, m) => format!("{m} minutes"),
        (1, 0) => "1 hour".into(),
        (1, m) => format!("1 hour and {m} minutes"),
        (h, 0) => format!("{h} hours"),
        (h, m) => format!("{h} hours and {m} minutes"),
    }
}

/// Table implements Display to format a two-dimensional table as markdown,
/// following https://github.github.com/gfm/#tables-extension-.
pub struct Table<const N: usize> {
    header: [String; N],
    rows: Vec<[String; N]>,
}

impl<const N: usize> Table<N> {
    pub fn new(header: [String; N]) -> Self {
        Self { header, rows: Vec::new() }
    }

    pub fn add_row(&mut self, row: [String; N]) {
        self.rows.push(row);
    }

    fn write_row<'a, I: Iterator<Item = &'a str>>(
        &self,
        f: &mut fmt::Formatter<'_>,
        iter: I,
    ) -> fmt::Result {
        write!(f, "|")?;
        for cell in iter {
            write!(f, " {} |", escape_table_cell(cell))?;
        }
        writeln!(f)
    }
}

impl<const N: usize> fmt::Display for Table<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_row(f, self.header.iter().map(|s| s.as_str()))?;
        self.write_row(f, self.header.iter().map(|_| "-"))?;
        for row in &self.rows {
            self.write_row(f, row.iter().map(|s| s.as_str()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn relative_link_same_dir() {
        assert_eq!(
            relative_link(Path::new("welcome.md"), Path::new("hello-world.md")),
            "./hello-world.md".to_string()
        );
    }

    #[test]
    fn relative_link_subdir() {
        assert_eq!(
            relative_link(
                Path::new("hello-world.md"),
                Path::new("hello-world/foo.md")
            ),
            "./hello-world/foo.md".to_string()
        );
    }

    #[test]
    fn relative_link_parent_dir() {
        assert_eq!(
            relative_link(
                Path::new("references/foo.md"),
                Path::new("hello-world.md")
            ),
            "../hello-world.md".to_string()
        );
    }

    #[test]
    fn relative_link_deep_parent_dir() {
        assert_eq!(
            relative_link(
                Path::new("references/foo/bar.md"),
                Path::new("hello-world.md")
            ),
            "../../hello-world.md".to_string()
        );
    }

    #[test]
    fn relative_link_peer_dir() {
        assert_eq!(
            relative_link(
                Path::new("references/foo.md"),
                Path::new("hello-world/foo.md")
            ),
            "../hello-world/foo.md".to_string()
        );
    }

    #[test]
    fn duration_no_time() {
        assert_eq!(duration(0), "0 minutes");
    }

    #[test]
    fn duration_single_minute() {
        assert_eq!(duration(1), "1 minute");
    }

    #[test]
    fn duration_two_minutes() {
        assert_eq!(duration(2), "2 minutes");
    }

    #[test]
    fn duration_seven_minutes() {
        assert_eq!(duration(7), "10 minutes");
    }

    #[test]
    fn duration_hour() {
        assert_eq!(duration(60), "1 hour");
    }

    #[test]
    fn duration_hour_mins() {
        assert_eq!(duration(61), "1 hour and 5 minutes");
    }

    #[test]
    fn duration_hours() {
        assert_eq!(duration(120), "2 hours");
    }

    #[test]
    fn duration_hours_mins() {
        assert_eq!(duration(130), "2 hours and 10 minutes");
    }

    #[test]
    fn duration_max_does_not_overflow() {
        assert!(!duration(u64::MAX).is_empty());
    }

    #[test]
    fn table() {
        let mut table = Table::new(["a".into(), "b".into()]);
        table.add_row(["a1".into(), "b1".into()]);
        table.add_row(["a2".into(), "b2".into()]);
        assert_eq!(
            format!("{}", table),
            "| a | b |\n| - | - |\n| a1 | b1 |\n| a2 | b2 |\n"
        );
    }

    #[test]
    fn relative_link_encodes_schemes_html_attrs_and_control_chars() {
        assert_eq!(
            relative_link(Path::new("welcome.md"), Path::new("javascript:alert(1)")),
            "./javascript%3Aalert%281%29"
        );
        assert_eq!(
            relative_link(
                Path::new("welcome.md"),
                Path::new("data:text/html,<script>alert(1)</script>")
            ),
            "./data%3Atext/html%2C%3Cscript%3Ealert%281%29%3C/script%3E"
        );
        assert_eq!(
            relative_link(
                Path::new("welcome.md"),
                Path::new("slide.md\" onclick=\"alert(1)")
            ),
            "./slide.md%22%20onclick%3D%22alert%281%29"
        );
        assert_eq!(
            relative_link(Path::new("welcome.md"), Path::new("a\nb\rc\0\x1b.md")),
            "./a%0Ab%0Dc%00%1B.md"
        );
        assert_eq!(
            relative_link(Path::new("welcome.md"), Path::new("//evil.example/x.md")),
            "./evil.example/x.md"
        );
    }

    #[test]
    fn relative_link_clamps_parent_traversal_to_book_root() {
        assert_eq!(
            relative_link(Path::new("welcome.md"), Path::new("../../outside.html")),
            "./outside.html"
        );
        assert_eq!(
            relative_link(
                Path::new("references/foo.md"),
                Path::new("references/../../outside.html")
            ),
            "../outside.html"
        );
        assert_eq!(
            relative_link(
                Path::new("references/foo.md"),
                Path::new("hello-world/sub/../foo.md")
            ),
            "../hello-world/foo.md"
        );
    }

    #[test]
    fn table_escapes_pipes_and_control_characters() {
        let mut table = Table::new(["Slide".into(), "Duration".into()]);
        table.add_row([
            "A | B\r\n<script>alert(1)</script>\x1b[31m\0".into(),
            "5 minutes".into(),
        ]);
        table.add_row([r"Already \| escaped and \\| unescaped".into(), "5".into()]);
        table.add_row(["`Box<T>` & MaybeUninit<T>".into(), "10 minutes".into()]);
        assert_eq!(
            format!("{}", table),
            concat!(
                "| Slide | Duration |\n",
                "| - | - |\n",
                "| A \\| B <script>alert(1)</script>[31m | 5 minutes |\n",
                "| Already \\| escaped and \\\\\\| unescaped | 5 |\n",
                "| `Box<T>` & MaybeUninit<T> | 10 minutes |\n",
            )
        );
    }

    #[test]
    fn sanitize_inline_text_neutralizes_line_breaks_and_controls() {
        assert_eq!(
            sanitize_inline_text("Day 1\r\nMorning\t\x1b[31m\0\u{2028}End"),
            "Day 1 Morning [31m End"
        );
    }
}
