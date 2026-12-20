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

use crate::course::Slide;
use mdbook_preprocessor::book::Chapter;

/// Insert timing information for this slide into the speaker notes.
pub fn insert_timing_info(slide: &Slide, chapter: &mut Chapter) {
    if slide.minutes > 0
        && !slide.is_sub_chapter(chapter)
        && chapter.content.contains("<details>")
    {
        // Include the minutes in the speaker notes.
        let minutes = slide.minutes;
        let plural = if slide.minutes == 1 { "minute" } else { "minutes" };
        let mut subslides = "";
        if slide.source_paths.len() > 1 {
            subslides = "and its sub-slides ";
        }
        let timing_message =
            format!("This slide {subslides}should take about {minutes} {plural}. ");
        chapter.content = chapter.content.replacen(
            "<details>",
            &format!("<details>\n{timing_message}"),
            1,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn inserts_timing_info_only_into_first_details_block() {
        let slide = Slide {
            name: "Intro".into(),
            minutes: 5,
            source_paths: vec![PathBuf::from("intro.md")],
        };
        let mut chapter = Chapter::new(
            "Intro",
            "# Intro\n\n<details>\nFirst notes\n</details>\n\n<details>\nSecond block\n</details>\n"
                .into(),
            "intro.md",
            vec![],
        );

        insert_timing_info(&slide, &mut chapter);

        assert_eq!(
            chapter.content,
            "# Intro\n\n<details>\nThis slide should take about 5 minutes. \nFirst notes\n</details>\n\n<details>\nSecond block\n</details>\n"
        );
    }

    #[test]
    fn leaves_subchapter_and_zero_minute_slide_unchanged() {
        let slide = Slide {
            name: "Parent".into(),
            minutes: 10,
            source_paths: vec![PathBuf::from("parent.md"), PathBuf::from("sub.md")],
        };
        let original = "# Sub\n<details>\nNotes\n</details>\n";
        let mut sub_chapter = Chapter::new("Sub", original.into(), "sub.md", vec![]);
        insert_timing_info(&slide, &mut sub_chapter);
        assert_eq!(sub_chapter.content, original);

        let zero_slide = Slide {
            name: "Zero".into(),
            minutes: 0,
            source_paths: vec![PathBuf::from("zero.md")],
        };
        let mut zero_chapter =
            Chapter::new("Zero", original.into(), "zero.md", vec![]);
        insert_timing_info(&zero_slide, &mut zero_chapter);
        assert_eq!(zero_chapter.content, original);
    }
}
