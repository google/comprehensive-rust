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

use anyhow::{Context, ensure};
use clap::{Arg, Command};
use mdbook_course::course::Courses;
use mdbook_course::{replacements, timing_info};
use mdbook_preprocessor::PreprocessorContext;
use mdbook_preprocessor::book::{Book, BookItem};
use std::io::{Read, stdin, stdout};
use std::process;

const MAX_STDIN_JSON_BYTES: u64 = 64 * 1024 * 1024;

fn main() {
    pretty_env_logger::init();
    let app = Command::new("mdbook-course")
        .about("mdbook preprocessor for Comprehensive Rust")
        .subcommand(
            Command::new("supports").arg(Arg::new("renderer").required(true)),
        );
    let matches = app.get_matches();

    if matches.subcommand_matches("supports").is_some() {
        // Support all renderers.
        process::exit(0);
    }

    if let Err(e) = preprocess() {
        eprintln!("{}", e);
        process::exit(1);
    }
}

fn parse_input_bounded(
    reader: impl Read,
    max_bytes: u64,
) -> anyhow::Result<(PreprocessorContext, Book)> {
    let mut buf = Vec::new();
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .context("Failed to read preprocessor input from stdin")?;
    ensure!(
        (buf.len() as u64) <= max_bytes,
        "Preprocessor stdin JSON exceeds maximum size of {max_bytes} bytes"
    );
    mdbook_preprocessor::parse_input(buf.as_slice())
}

fn process_items(
    items: &mut [BookItem],
    courses: &Courses,
    remaining_budget: &mut usize,
) -> anyhow::Result<()> {
    for item in items {
        if let BookItem::Chapter(chapter) = item {
            if let Some((course, session, segment, slide)) =
                courses.find_slide(chapter)
            {
                timing_info::insert_timing_info(slide, chapter);
                replacements::replace(
                    courses,
                    Some(course),
                    Some(session),
                    Some(segment),
                    chapter,
                    remaining_budget,
                )?;
            } else {
                // Outside of a course, just perform replacements.
                replacements::replace(
                    courses,
                    None,
                    None,
                    None,
                    chapter,
                    remaining_budget,
                )?;
            }
            process_items(&mut chapter.sub_items, courses, remaining_budget)?;
        }
    }
    Ok(())
}

fn preprocess_book(book: Book, max_expansion_bytes: usize) -> anyhow::Result<Book> {
    let (courses, mut book) = Courses::extract_structure(book)?;
    let mut remaining_budget = max_expansion_bytes;
    process_items(&mut book.items, &courses, &mut remaining_budget)?;
    Ok(book)
}

fn preprocess() -> anyhow::Result<()> {
    let (_, book) = parse_input_bounded(stdin(), MAX_STDIN_JSON_BYTES)?;
    let book = preprocess_book(book, MAX_STDIN_JSON_BYTES as usize)?;

    serde_json::to_writer(stdout(), &book)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdbook_preprocessor::book::Chapter;

    #[test]
    fn rejects_oversized_stdin_json() {
        let oversized = vec![b' '; 129];
        let err = parse_input_bounded(oversized.as_slice(), 128).unwrap_err();
        assert!(format!("{err:#}").contains("exceeds maximum size"));
    }

    #[test]
    fn parses_bounded_stdin_json() {
        let valid = r#"[{"root":".","config":{"book":{}},"renderer":"html","mdbook_version":"0.5.3"},{"items":[]}]"#;
        let (_, book) =
            parse_input_bounded(valid.as_bytes(), valid.len() as u64).unwrap();
        assert!(book.items.is_empty());
    }

    #[test]
    fn preprocess_propagates_directive_budget_errors_across_chapters() {
        let mut book = Book::new();
        let mut ch1 = Chapter::new(
            "Intro",
            "---\ncourse: Rust\nsession: Day 1\nminutes: 10\n---\n{{%course outline}}\n"
                .into(),
            "intro.md",
            vec![],
        );
        ch1.sub_items.push(BookItem::Chapter(Chapter::new(
            "Sub",
            "---\nminutes: 5\n---\n{{%course outline}}\n".into(),
            "sub.md",
            vec![],
        )));
        book.items.push(BookItem::Chapter(ch1));

        // First expansion succeeds, second exhausts budget and fails
        // preprocess_book.
        let err = preprocess_book(book, 120).unwrap_err();
        assert!(format!("{err:#}").contains("output byte budget"));
    }
}
