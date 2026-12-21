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

use crate::course::{Course, Courses, Segment, Session};
use anyhow::ensure;
use mdbook_preprocessor::book::Chapter;
use regex::Regex;
use std::borrow::Cow;
use std::collections::HashMap;

/// Maximum number of directives expanded within a single chapter.
pub const MAX_DIRECTIVES_PER_CHAPTER: usize = 64;

lazy_static::lazy_static! {
    static ref DIRECTIVE: Regex = Regex::new(r#"\{\{%([^}]*)}}"#).unwrap();
}

/// Replace supported directives with the relevant content.
///
/// See the mdbook-course README for details.
pub fn replace(
    courses: &Courses,
    course: Option<&Course>,
    session: Option<&Session>,
    segment: Option<&Segment>,
    chapter: &mut Chapter,
    remaining_budget: &mut usize,
) -> anyhow::Result<()> {
    let Some(source_path) = &chapter.source_path else {
        return Ok(());
    };
    let mut matches = DIRECTIVE.captures_iter(&chapter.content).peekable();
    if matches.peek().is_none() {
        return Ok(());
    }

    let mut session_outline: Option<String> = None;
    let mut segment_outline: Option<String> = None;
    let mut course_schedule: Option<String> = None;
    let mut named_course_schedules: HashMap<String, String> = HashMap::new();

    let mut directive_count = 0usize;
    let mut output = String::with_capacity(chapter.content.len());
    let mut last_end = 0usize;

    for captures in matches {
        directive_count += 1;
        ensure!(
            directive_count <= MAX_DIRECTIVES_PER_CHAPTER,
            "chapter {:?} exceeds maximum of {MAX_DIRECTIVES_PER_CHAPTER} directives",
            source_path
        );

        let full_match = captures.get(0).unwrap();
        let directive_str = captures[1].trim();
        let directive: Vec<_> = directive_str.split_whitespace().collect();
        let replacement: Cow<'_, str> = match directive.as_slice() {
            ["session", "outline"] if session.is_some() => Cow::Borrowed(
                session_outline
                    .get_or_insert_with(|| session.unwrap().outline())
                    .as_str(),
            ),
            ["segment", "outline"] if segment.is_some() => Cow::Borrowed(
                segment_outline
                    .get_or_insert_with(|| segment.unwrap().outline())
                    .as_str(),
            ),
            ["course", "outline"] if course.is_some() => Cow::Borrowed(
                course_schedule
                    .get_or_insert_with(|| course.unwrap().schedule())
                    .as_str(),
            ),
            ["course", "outline", course_name @ ..] => {
                let course_name = course_name.join(" ");
                if let Some(cached) = named_course_schedules.get(&course_name) {
                    Cow::Borrowed(cached.as_str())
                } else if let Some(found) = courses.find_course(&course_name) {
                    let rendered = found.schedule();
                    let entry = named_course_schedules
                        .entry(course_name)
                        .or_insert(rendered);
                    Cow::Borrowed(entry.as_str())
                } else {
                    Cow::Owned(format!("not found - {}", full_match.as_str()))
                }
            }
            _ => Cow::Borrowed(directive_str),
        };

        *remaining_budget =
            remaining_budget.checked_sub(replacement.len()).ok_or_else(|| {
                anyhow::anyhow!(
                    "directive expansion exceeds output byte budget in {:?}",
                    source_path
                )
            })?;

        output.push_str(&chapter.content[last_end..full_match.start()]);
        output.push_str(&replacement);
        last_end = full_match.end();
    }

    output.push_str(&chapter.content[last_end..]);
    chapter.content = output;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdbook_preprocessor::book::{Book, BookItem};

    fn sample_courses() -> Courses {
        let mut book = Book::new();
        let mut seg = Chapter::new(
            "Intro",
            "---\ncourse: Fundamentals\nsession: Day 1\nminutes: 10\n---\n# Intro\n"
                .into(),
            "intro.md",
            vec![],
        );
        seg.sub_items.push(BookItem::Chapter(Chapter::new(
            "Topic",
            "---\nminutes: 15\n---\n# Topic\n".into(),
            "intro/topic.md",
            vec![],
        )));
        book.items.push(BookItem::Chapter(seg));
        let (courses, _) = Courses::extract_structure(book).unwrap();
        courses
    }

    #[test]
    fn expands_course_session_and_segment_directives() {
        let courses = sample_courses();
        let course = &courses.courses[0];
        let session = &course.sessions[0];
        let segment = &session.segments[0];

        let mut chapter = Chapter::new(
            "Outline",
            "A\n{{%course outline}}\nB\n{{%session outline}}\nC\n{{%segment outline}}\nD\n{{%course outline Fundamentals}}\nE\n{{%course outline Missing}}\n"
                .into(),
            "outline.md",
            vec![],
        );
        let mut budget = 64 * 1024;
        replace(
            &courses,
            Some(course),
            Some(session),
            Some(segment),
            &mut chapter,
            &mut budget,
        )
        .unwrap();

        assert!(chapter.content.contains(&course.schedule()));
        assert!(chapter.content.contains(&session.outline()));
        assert!(chapter.content.contains(&segment.outline()));
        assert!(chapter.content.contains("not found - {{%course outline Missing}}"));
        assert!(budget < 64 * 1024);
    }

    #[test]
    fn rejects_chapters_exceeding_max_directives() {
        let courses = sample_courses();
        let course = &courses.courses[0];
        let content = "{{%course outline}}\n".repeat(MAX_DIRECTIVES_PER_CHAPTER + 1);
        let mut chapter = Chapter::new("Many", content, "many.md", vec![]);
        let mut budget = usize::MAX;
        let err =
            replace(&courses, Some(course), None, None, &mut chapter, &mut budget)
                .unwrap_err();
        assert!(format!("{err:#}").contains("exceeds maximum"));
    }

    #[test]
    fn rejects_single_chapter_exceeding_byte_budget() {
        let courses = sample_courses();
        let course = &courses.courses[0];
        let schedule_len = course.schedule().len();
        let mut chapter =
            Chapter::new("Big", "{{%course outline}}".into(), "big.md", vec![]);
        let mut budget = schedule_len - 1;
        let err =
            replace(&courses, Some(course), None, None, &mut chapter, &mut budget)
                .unwrap_err();
        assert!(format!("{err:#}").contains("output byte budget"));
    }

    #[test]
    fn rejects_combined_multi_chapter_expansion_exceeding_budget() {
        let courses = sample_courses();
        let course = &courses.courses[0];
        let schedule_len = course.schedule().len();
        let mut budget = schedule_len + (schedule_len / 2);

        let mut ch1 =
            Chapter::new("Ch1", "{{%course outline}}".into(), "ch1.md", vec![]);
        let mut ch2 =
            Chapter::new("Ch2", "{{%course outline}}".into(), "ch2.md", vec![]);

        replace(&courses, Some(course), None, None, &mut ch1, &mut budget).unwrap();
        let err = replace(&courses, Some(course), None, None, &mut ch2, &mut budget)
            .unwrap_err();
        assert!(format!("{err:#}").contains("output byte budget"));
    }
}
