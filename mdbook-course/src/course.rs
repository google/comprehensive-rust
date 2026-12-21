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

//! Representation of Comprehensive Rust as a hierarchy of types.
//!
//! ```ignore
//! Courses -- a collection of courses
//!   Course -- the level of content at which students enroll (fundamentals, android, etc.)
//!     Session -- a block of instructional time (typically morning or afternoon)
//!       Segment -- a collection of slides with a related theme
//!         Slide -- a single topic (may be represented by multiple mdBook chapters)
//! ```
//!
//! This structure is parsed from the format of the book using a combination of
//! the order in which chapters are listed in `SUMMARY.md` and annotations in
//! the frontmatter of each chapter.
//!
//! A book contains a sequence of BookItems, each of which can contain
//! sub-items. A top-level item can potentially introduce a new course, session,
//! segment, and slide all in the same item. If the item has a `course` property
//! in its frontmatter, then it introduces a new course. If it has a `session`
//! property, then it introduces a new session. A top-level item always
//! corresponds 1-to-1 with a segment (as long as it is a chapter), and that
//! item becomes the first slide in that segment. Any other sub-items of the
//! top-level item are treated as further slides in the same segment.

use crate::frontmatter::{Frontmatter, split_frontmatter};
use crate::markdown::{Table, duration, sanitize_inline_text};
use mdbook_preprocessor::book::{Book, BookItem, Chapter};
use std::collections::HashMap;
use std::fmt::Write;
use std::path::PathBuf;

/// Duration, in minutes, of breaks between segments in the course.
const BREAK_DURATION: u64 = 10;

/// Courses is simply a collection of Courses.
///
/// Non-instructional material (such as the introduction) has `course: none` and
/// is not included in this data structure.
#[derive(Default, Debug)]
pub struct Courses {
    pub courses: Vec<Course>,
    course_index: HashMap<String, usize>,
    slide_index: HashMap<PathBuf, (usize, usize, usize, usize)>,
    indexed: bool,
}

/// A Course is the level of content at which students enroll.
///
/// Courses are identified by the `course` property in a session's frontmatter.
/// All sessions with the same value for `course` are grouped into a Course.
#[derive(Default, Debug)]
pub struct Course {
    pub name: String,
    pub sessions: Vec<Session>,
}

/// A Session is a block of instructional time, containing segments. Typically a
/// full day of instruction contains two sessions: morning and afternoon.
///
/// A session is identified by the `session` property in the session's
/// frontmatter. There can be only one session with a given name in a course.
#[derive(Default, Debug)]
pub struct Session {
    pub name: String,
    pub segments: Vec<Segment>,
    target_minutes: u64,
}

/// A Segment is a collection of slides with a related theme.
///
/// A segment is identified as a top-level chapter within a session.
#[derive(Default, Debug)]
pub struct Segment {
    pub name: String,
    pub slides: Vec<Slide>,
}

/// A Slide presents a single topic. It may contain multiple mdBook chapters.
///
/// A slide is identified as an sub-chapter of a segment. Any sub-items of
/// that chapter are also included in the slide.
#[derive(Default, Debug)]
pub struct Slide {
    pub name: String,
    /// Minutes this slide should take to teach.
    pub minutes: u64,
    /// Source paths (`.md` files) in this slide.
    pub source_paths: Vec<PathBuf>,
}

impl Courses {
    /// Extract the course structure from the book. As a side-effect, the
    /// frontmatter is stripped from each slide.
    pub fn extract_structure(mut book: Book) -> anyhow::Result<(Self, Book)> {
        let mut courses = Courses::default();
        let mut course_indices: HashMap<String, usize> = HashMap::new();
        let mut session_indices: Vec<HashMap<String, usize>> = Vec::new();
        let mut current_course_name = None;
        let mut current_session_name = None;

        for item in &mut book.items {
            // We only want to process chapters, omitting part titles and separators.
            let BookItem::Chapter(chapter) = item else {
                continue;
            };

            let (frontmatter, content) = split_frontmatter(chapter)?;
            chapter.content = content;

            // If 'course' is given, use that course (if not 'none') and reset the
            // session.
            if let Some(course_name) = &frontmatter.course {
                current_session_name = None;
                if course_name == "none" {
                    current_course_name = None;
                } else {
                    current_course_name = Some(course_name.clone());
                }
            }

            // If 'session' is given, use that session.
            if let Some(session_name) = &frontmatter.session {
                current_session_name = Some(session_name.clone());
            }

            if current_course_name.is_some() && current_session_name.is_none() {
                anyhow::bail!(
                    "{:?}: 'session' must appear in frontmatter when 'course' appears",
                    chapter.path
                );
            }

            // If we have a course and session, then add this chapter to it as a
            // segment.
            if let (Some(course_name), Some(session_name)) =
                (&current_course_name, &current_session_name)
            {
                let course_idx = match course_indices.get(course_name).copied() {
                    Some(idx) => idx,
                    None => {
                        let idx = courses.courses.len();
                        courses.courses.push(Course::new(course_name));
                        course_indices.insert(course_name.clone(), idx);
                        session_indices.push(HashMap::new());
                        idx
                    }
                };
                let course = &mut courses.courses[course_idx];
                let sess_map = &mut session_indices[course_idx];
                let session_idx = match sess_map.get(session_name).copied() {
                    Some(idx) => idx,
                    None => {
                        let idx = course.sessions.len();
                        course.sessions.push(Session::new(session_name));
                        sess_map.insert(session_name.clone(), idx);
                        idx
                    }
                };
                let session = &mut course.sessions[session_idx];
                session.target_minutes = session
                    .target_minutes
                    .saturating_add(frontmatter.target_minutes.unwrap_or(0));
                session.add_segment(frontmatter, chapter)?;
            }
        }
        courses.course_index = course_indices;
        courses.rebuild_slide_index();
        Ok((courses, book))
    }

    fn rebuild_slide_index(&mut self) {
        self.slide_index.clear();
        for (ci, course) in self.courses.iter().enumerate() {
            for (si, session) in course.sessions.iter().enumerate() {
                for (segi, segment) in session.segments.iter().enumerate() {
                    for (sli, slide) in segment.slides.iter().enumerate() {
                        for path in &slide.source_paths {
                            self.slide_index
                                .entry(path.clone())
                                .or_insert((ci, si, segi, sli));
                        }
                    }
                }
            }
        }
        self.indexed = true;
    }

    /// Find a course by name.
    pub fn find_course(&self, name: impl AsRef<str>) -> Option<&Course> {
        let name = name.as_ref();
        if let Some(&idx) = self.course_index.get(name)
            && let Some(course) = self.courses.get(idx)
            && course.name == name
        {
            return Some(course);
        }
        if !self.indexed {
            return self.courses.iter().find(|c| c.name == name);
        }
        None
    }

    /// Find the slide generated from the given Chapter within these courses,
    /// returning the "path" to that slide.
    pub fn find_slide(
        &self,
        chapter: &Chapter,
    ) -> Option<(&Course, &Session, &Segment, &Slide)> {
        let source_path = chapter.source_path.as_ref()?;

        if let Some(&(ci, si, segi, sli)) = self.slide_index.get(source_path)
            && let Some(course) = self.courses.get(ci)
            && let Some(session) = course.sessions.get(si)
            && let Some(segment) = session.segments.get(segi)
            && let Some(slide) = segment.slides.get(sli)
            && slide.source_paths.contains(source_path)
        {
            return Some((course, session, segment, slide));
        }

        if !self.indexed {
            for course in self {
                for session in course {
                    for segment in session {
                        for slide in segment {
                            if slide.source_paths.contains(source_path) {
                                return Some((course, session, segment, slide));
                            }
                        }
                    }
                }
            }
        }

        None
    }
}

impl<'a> IntoIterator for &'a Courses {
    type Item = &'a Course;
    type IntoIter = std::slice::Iter<'a, Course>;

    fn into_iter(self) -> Self::IntoIter {
        self.courses.iter()
    }
}

impl Course {
    fn new(name: impl Into<String>) -> Self {
        Course { name: name.into(), ..Default::default() }
    }

    /// Return the total duration of this course, as the sum of all segment
    /// durations.
    ///
    /// This includes breaks between segments, but does not count time between
    /// between sessions.
    pub fn minutes(&self) -> u64 {
        self.into_iter().map(|s| s.minutes()).fold(0, u64::saturating_add)
    }

    /// Return the target duration of this course, as the sum of all segment
    /// target durations.
    ///
    /// This includes breaks between segments, but does not count time between
    /// sessions.
    pub fn target_minutes(&self) -> u64 {
        self.into_iter().map(|s| s.target_minutes()).fold(0, u64::saturating_add)
    }

    /// Generate a Markdown schedule for this course, for placement at the given
    /// path.
    pub fn schedule(&self) -> String {
        let mut outline = String::from("Course schedule:\n");
        for session in self {
            writeln!(
                &mut outline,
                " * {} ({}, including breaks)\n",
                sanitize_inline_text(&session.name),
                duration(session.minutes())
            )
            .unwrap();
            let mut segments = Table::new(["Segment".into(), "Duration".into()]);
            for segment in session {
                // Skip short segments (welcomes, wrap-up, etc.)
                if segment.minutes() == 0 {
                    continue;
                }
                segments
                    .add_row([segment.name.clone(), duration(segment.minutes())]);
            }
            writeln!(&mut outline, "{}\n", segments).unwrap();
        }
        outline
    }
}

impl<'a> IntoIterator for &'a Course {
    type Item = &'a Session;
    type IntoIter = std::slice::Iter<'a, Session>;

    fn into_iter(self) -> Self::IntoIter {
        self.sessions.iter()
    }
}

impl Session {
    fn new(name: impl Into<String>) -> Self {
        Session { name: name.into(), ..Default::default() }
    }

    /// Add a new segment to the session, representing sub-items as slides.
    fn add_segment(
        &mut self,
        frontmatter: Frontmatter,
        chapter: &mut Chapter,
    ) -> anyhow::Result<()> {
        let mut segment = Segment::new(&chapter.name);
        segment.add_slide(frontmatter, chapter, false)?;
        for sub_chapter in &mut chapter.sub_items {
            let BookItem::Chapter(sub_chapter) = sub_chapter else {
                continue;
            };
            let (frontmatter, content) = split_frontmatter(sub_chapter)?;
            sub_chapter.content = content;

            segment.add_slide(frontmatter, sub_chapter, true)?;
        }
        self.segments.push(segment);
        Ok(())
    }

    /// Generate a Markdown outline for this session, for placement at the given
    /// path.
    pub fn outline(&self) -> String {
        let mut segments = Table::new(["Segment".into(), "Duration".into()]);
        for segment in self {
            // Skip short segments (welcomes, wrap-up, etc.)
            if segment.minutes() == 0 {
                continue;
            }
            segments.add_row([segment.name.clone(), duration(segment.minutes())]);
        }
        format!(
            "Including {BREAK_DURATION} minute breaks, this session should take about {}. It contains:\n\n{}",
            duration(self.minutes()),
            segments
        )
    }

    /// Return the total duration of this session.
    pub fn minutes(&self) -> u64 {
        let instructional_time: u64 =
            self.into_iter().map(|s| s.minutes()).fold(0, u64::saturating_add);
        if instructional_time == 0 {
            return instructional_time;
        }
        let breaks =
            (self.into_iter().filter(|s| s.minutes() > 0).count().saturating_sub(1)
                as u64)
                .saturating_mul(BREAK_DURATION);
        instructional_time.saturating_add(breaks)
    }

    /// Return the target duration of this session.
    ///
    /// This includes breaks between segments.
    pub fn target_minutes(&self) -> u64 {
        if self.target_minutes > 0 { self.target_minutes } else { self.minutes() }
    }
}

impl<'a> IntoIterator for &'a Session {
    type Item = &'a Segment;
    type IntoIter = std::slice::Iter<'a, Segment>;

    fn into_iter(self) -> Self::IntoIter {
        self.segments.iter()
    }
}

impl Segment {
    fn new(name: impl Into<String>) -> Self {
        Segment { name: name.into(), ..Default::default() }
    }

    /// Create a slide from a chapter. If `recurse` is true, sub-items of this
    /// chapter are included in this slide as well.
    fn add_slide(
        &mut self,
        frontmatter: Frontmatter,
        chapter: &mut Chapter,
        recurse: bool,
    ) -> anyhow::Result<()> {
        let mut slide = Slide::new(frontmatter, chapter);

        if recurse {
            slide.add_sub_chapters(chapter)?;
        }
        self.slides.push(slide);
        Ok(())
    }

    /// Return the total duration of this segment (the sum of the durations of
    /// the enclosed slides).
    pub fn minutes(&self) -> u64 {
        self.into_iter().map(|s| s.minutes()).fold(0, u64::saturating_add)
    }

    pub fn outline(&self) -> String {
        let mut slides = Table::new(["Slide".into(), "Duration".into()]);
        for slide in self {
            if slide.minutes() == 0 {
                continue;
            }
            slides.add_row([slide.name.clone(), duration(slide.minutes())]);
        }
        format!(
            "This segment should take about {}. It contains:\n\n{}",
            duration(self.minutes()),
            slides,
        )
    }
}

impl<'a> IntoIterator for &'a Segment {
    type Item = &'a Slide;
    type IntoIter = std::slice::Iter<'a, Slide>;

    fn into_iter(self) -> Self::IntoIter {
        self.slides.iter()
    }
}

impl Slide {
    fn new(frontmatter: Frontmatter, chapter: &Chapter) -> Self {
        let mut slide = Self { name: chapter.name.clone(), ..Default::default() };
        slide.add_frontmatter(&frontmatter);
        slide.push_source_path(&chapter.source_path);
        slide
    }

    fn add_frontmatter(&mut self, frontmatter: &Frontmatter) {
        self.minutes = self.minutes.saturating_add(frontmatter.minutes.unwrap_or(0));
    }

    fn push_source_path(&mut self, source_path: &Option<PathBuf>) {
        if let Some(source_path) = &source_path {
            self.source_paths.push(source_path.clone());
        }
    }

    /// Add sub-chapters of this chapter to this slide (recursively).
    fn add_sub_chapters(&mut self, chapter: &mut Chapter) -> anyhow::Result<()> {
        for sub_slide in &mut chapter.sub_items {
            let BookItem::Chapter(sub_slide) = sub_slide else {
                continue;
            };
            let (frontmatter, content) = split_frontmatter(sub_slide)?;
            sub_slide.content = content;

            if frontmatter.course.is_some() || frontmatter.session.is_some() {
                anyhow::bail!(
                    "{:?}: sub-slides may not have 'course' or 'session' set",
                    sub_slide.path
                );
            }
            self.add_frontmatter(&frontmatter);
            self.push_source_path(&sub_slide.source_path);
            self.add_sub_chapters(sub_slide)?;
        }
        Ok(())
    }

    /// Determine whether the given chapter is a sub-chapter of this slide.
    pub fn is_sub_chapter(&self, chapter: &Chapter) -> bool {
        // The first `source_path` in the slide is the "parent" chapter, so anything
        // else is a sub-chapter.
        chapter.source_path.as_ref() != self.source_paths.first()
    }

    /// Return the total duration of this slide.
    pub fn minutes(&self) -> u64 {
        self.minutes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_sanitizes_session_and_segment_names() {
        let course = Course {
            name: "Fundamentals".into(),
            sessions: vec![Session {
                name: "Day 1\n## Injected\x1b[31m".into(),
                segments: vec![Segment {
                    name: "Intro | Break\nRow".into(),
                    slides: vec![Slide {
                        name: "Slide 1".into(),
                        minutes: 10,
                        source_paths: vec![],
                    }],
                }],
                target_minutes: 10,
            }],
        };

        let rendered = course.schedule();
        assert!(
            rendered.contains(
                " * Day 1 ## Injected[31m (10 minutes, including breaks)\n"
            )
        );
        assert!(rendered.contains("| Intro \\| Break Row | 10 minutes |\n"));
        assert!(!rendered.contains('\x1b'));
    }

    #[test]
    fn find_slide_preserves_first_match_for_parent_subchapter_and_duplicate() {
        let mut book = Book::new();
        let mut seg1 = Chapter::new(
            "Segment 1",
            "---\ncourse: Rust\nsession: Morning\nminutes: 5\n---\n# Seg 1\n".into(),
            "seg1.md",
            vec![],
        );
        let mut slide_parent = Chapter::new(
            "Parent Slide",
            "---\nminutes: 10\n---\n# Parent\n".into(),
            "shared.md",
            vec![],
        );
        slide_parent.sub_items.push(BookItem::Chapter(Chapter::new(
            "Sub Slide",
            "---\nminutes: 3\n---\n# Sub\n".into(),
            "sub.md",
            vec![],
        )));
        seg1.sub_items.push(BookItem::Chapter(slide_parent));

        let seg2 = Chapter::new(
            "Segment 2",
            "---\nminutes: 7\n---\n# Seg 2\n".into(),
            "shared.md",
            vec![],
        );

        book.items.push(BookItem::Chapter(seg1));
        book.items.push(BookItem::Chapter(seg2));

        let (courses, _) = Courses::extract_structure(book).unwrap();

        let parent_lookup = Chapter::new("", String::new(), "shared.md", vec![]);
        let (c, s, seg, slide) = courses.find_slide(&parent_lookup).unwrap();
        assert_eq!(c.name, "Rust");
        assert_eq!(s.name, "Morning");
        assert_eq!(seg.name, "Segment 1");
        assert_eq!(slide.name, "Parent Slide");
        assert!(!slide.is_sub_chapter(&parent_lookup));

        let sub_lookup = Chapter::new("", String::new(), "sub.md", vec![]);
        let (_, _, seg, slide) = courses.find_slide(&sub_lookup).unwrap();
        assert_eq!(seg.name, "Segment 1");
        assert_eq!(slide.name, "Parent Slide");
        assert!(slide.is_sub_chapter(&sub_lookup));

        let missing = Chapter::new("", String::new(), "missing.md", vec![]);
        assert!(courses.find_slide(&missing).is_none());
    }

    #[test]
    fn find_slide_handles_many_chapters_efficiently() {
        let mut book = Book::new();
        let total = 2_000usize;
        for i in 0..total {
            let content = format!(
                "---\ncourse: Course-{}\nsession: Session-{}\nminutes: 1\n---\n# Slide {i}\n",
                i % 20,
                i % 50
            );
            book.items.push(BookItem::Chapter(Chapter::new(
                &format!("Slide {i}"),
                content,
                format!("slides/slide-{i}.md"),
                vec![],
            )));
        }

        let (courses, book) = Courses::extract_structure(book).unwrap();
        let mut found = 0usize;
        for item in &book.items {
            if let BookItem::Chapter(chapter) = item {
                let (_, _, _, slide) = courses.find_slide(chapter).unwrap();
                assert_eq!(slide.name, chapter.name);
                found += 1;
            }
        }
        assert_eq!(found, total);
    }
}
