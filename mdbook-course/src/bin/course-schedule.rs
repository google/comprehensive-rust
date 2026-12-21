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

use clap::Command;
use mdbook_course::course::Courses;
use mdbook_course::markdown::{duration, sanitize_inline_text};
use mdbook_driver::MDBook;
use std::fmt::Write as _;

fn build_cli() -> Command {
    Command::new("course-schedule")
        .about("Show course schedule summaries for Comprehensive Rust")
        .subcommand(Command::new("sessions").about("Show session summary (default)"))
        .subcommand(Command::new("pr").about("Show summary for a PR"))
}

fn render_summary(
    subcommand: Option<&str>,
    courses: &Courses,
) -> anyhow::Result<String> {
    match subcommand {
        Some("sessions") | None => Ok(format_session_summary(courses)),
        Some("pr") => Ok(format_pr_summary(courses)),
        Some(other) => anyhow::bail!("unsupported subcommand: {other}"),
    }
}

fn main() -> anyhow::Result<()> {
    pretty_env_logger::init();
    let matches = build_cli().get_matches();

    let root_dir = ".";
    let mdbook = MDBook::load(root_dir).expect("Unable to load the book");
    let (courses, _) = Courses::extract_structure(mdbook.book)
        .expect("Unable to extract course structure");

    let output = render_summary(matches.subcommand_name(), &courses)?;
    print!("{output}");
    Ok(())
}

fn timediff(actual: u64, target: u64, slop: u64) -> String {
    if actual > target.saturating_add(slop) {
        format!(
            "{} (\u{23f0} *{} too long*)",
            duration(actual),
            duration(actual - target),
        )
    } else if actual.saturating_add(slop) < target {
        format!("{}: ({} short)", duration(actual), duration(target - actual),)
    } else {
        duration(actual).to_string()
    }
}

fn format_session_summary(courses: &Courses) -> String {
    let mut out = String::new();
    for course in courses {
        if course.target_minutes() == 0 {
            continue;
        }
        let course_name = sanitize_inline_text(&course.name);
        for session in course {
            let session_name = sanitize_inline_text(&session.name);
            let _ = writeln!(out, "### {} // {}", course_name, session_name);
            let _ = writeln!(
                out,
                "_{}_",
                timediff(session.minutes(), session.target_minutes(), 15)
            );
            out.push('\n');
            for segment in session {
                let _ = writeln!(
                    out,
                    "* {} - _{}_",
                    sanitize_inline_text(&segment.name),
                    duration(segment.minutes())
                );
            }
            out.push('\n');
        }
    }
    out
}

fn format_pr_summary(courses: &Courses) -> String {
    let mut out = String::new();
    out.push_str("## Course Schedule\n");
    out.push_str(
        "With this pull request applied, the course schedule is as follows:\n",
    );
    for course in courses {
        if course.target_minutes() == 0 {
            continue;
        }
        let _ = writeln!(out, "### {}", sanitize_inline_text(&course.name));
        let _ = writeln!(
            out,
            "_{}_",
            timediff(course.minutes(), course.target_minutes(), 15)
        );

        for session in course {
            let _ = writeln!(
                out,
                "* {} - _{}_",
                sanitize_inline_text(&session.name),
                timediff(session.minutes(), session.target_minutes(), 5)
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdbook_course::course::{Course, Segment, Session, Slide};

    fn sample_courses_with_leading_empty_course() -> Courses {
        let mut empty_session = Session::default();
        empty_session.name = "Empty".into();
        let mut active_session = Session::default();
        active_session.name = "Morning".into();
        active_session.segments = vec![Segment {
            name: "Intro".into(),
            slides: vec![Slide {
                name: "S1".into(),
                minutes: 10,
                source_paths: vec![],
            }],
        }];
        let mut courses = Courses::default();
        courses.courses = vec![
            Course { name: "Zero Course".into(), sessions: vec![empty_session] },
            Course { name: "Real Course".into(), sessions: vec![active_session] },
        ];
        courses
    }

    #[test]
    fn summaries_sanitize_control_characters_and_newlines() {
        let mut session = Session::default();
        session.name = "Morning\r\n\x1b[31m".into();
        session.segments = vec![Segment {
            name: "Intro\n* Injected\0".into(),
            slides: vec![Slide {
                name: "S1".into(),
                minutes: 10,
                source_paths: vec![],
            }],
        }];
        let mut courses = Courses::default();
        courses.courses =
            vec![Course { name: "Rust\n## Fake".into(), sessions: vec![session] }];

        let session_out = format_session_summary(&courses);
        assert!(session_out.contains("### Rust ## Fake // Morning [31m\n"));
        assert!(session_out.contains("* Intro * Injected - _10 minutes_\n"));
        assert!(!session_out.contains('\x1b'));
        assert!(!session_out.contains('\0'));

        let pr_out = format_pr_summary(&courses);
        assert!(pr_out.contains("### Rust ## Fake\n"));
        assert!(pr_out.contains("* Morning [31m - _10 minutes_\n"));
    }

    #[test]
    fn skips_zero_minute_courses_without_truncating_remaining_courses() {
        let courses = sample_courses_with_leading_empty_course();

        let session_out = format_session_summary(&courses);
        assert!(!session_out.contains("Zero Course"));
        assert!(session_out.contains("### Real Course // Morning\n"));

        let pr_out = format_pr_summary(&courses);
        assert!(!pr_out.contains("Zero Course"));
        assert!(pr_out.contains("### Real Course\n"));
    }

    #[test]
    fn cli_dispatches_sessions_and_pr_and_rejects_unknown_subcommands() {
        let courses = sample_courses_with_leading_empty_course();

        let sessions_matches = build_cli()
            .try_get_matches_from(["course-schedule", "sessions"])
            .unwrap();
        let sessions_out =
            render_summary(sessions_matches.subcommand_name(), &courses).unwrap();
        assert!(sessions_out.contains("### Real Course // Morning\n"));

        let default_matches =
            build_cli().try_get_matches_from(["course-schedule"]).unwrap();
        let default_out =
            render_summary(default_matches.subcommand_name(), &courses).unwrap();
        assert_eq!(default_out, sessions_out);

        let pr_matches =
            build_cli().try_get_matches_from(["course-schedule", "pr"]).unwrap();
        let pr_out = render_summary(pr_matches.subcommand_name(), &courses).unwrap();
        assert!(pr_out.contains("## Course Schedule\n"));
        assert!(pr_out.contains("### Real Course\n"));

        assert!(
            build_cli()
                .try_get_matches_from(["course-schedule", "segments"])
                .is_err()
        );
        assert!(render_summary(Some("segments"), &courses).is_err());
    }
}
