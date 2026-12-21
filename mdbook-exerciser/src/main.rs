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
use log::trace;
use mdbook_exerciser::{MAX_EXTRACTED_FILES, process_with_limit};
use mdbook_renderer::RenderContext;
use mdbook_renderer::book::{Book, BookItem};
use serde::{Deserialize, Serialize};
use std::fs::{self, remove_dir_all};
use std::io::{Read, stdin};
use std::path::{Component, Path, PathBuf};

const MAX_STDIN_JSON_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
struct Config {
    output_directory: String,
}

fn has_forbidden_control_char(s: &str) -> bool {
    s.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn resolve_output_directory(
    base_dir: &Path,
    configured: &str,
) -> anyhow::Result<PathBuf> {
    let rel = Path::new(configured);
    ensure!(
        !configured.is_empty()
            && !has_forbidden_control_char(configured)
            && !configured.contains('\\')
            && !configured.contains(':')
            && configured
                .split('/')
                .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
            && rel.components().all(|c| matches!(c, Component::Normal(_))),
        "Invalid output directory: {:?}",
        configured
    );
    let base_canon = base_dir.canonicalize().with_context(|| {
        format!("Failed to canonicalize base directory {:?}", base_dir)
    })?;
    let mut current = base_canon.clone();
    for component in rel.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                ensure!(
                    !meta.file_type().is_symlink(),
                    "Output directory path traverses a symlink: {:?}",
                    current
                );
                ensure!(
                    meta.file_type().is_dir(),
                    "Output directory path component is not a directory: {:?}",
                    current
                );
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("Failed to inspect output directory {:?}", current)
                });
            }
        }
    }
    ensure!(
        current.starts_with(&base_canon) && current != base_canon,
        "Output directory escapes base directory: {:?}",
        configured
    );
    Ok(current)
}

fn prepare_output_directory(
    base_dir: &Path,
    configured: &str,
) -> anyhow::Result<PathBuf> {
    let output_directory = resolve_output_directory(base_dir, configured)?;
    let base_canon = base_dir.canonicalize().with_context(|| {
        format!("Failed to canonicalize base directory {:?}", base_dir)
    })?;

    match fs::symlink_metadata(&output_directory) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_symlink() && meta.file_type().is_dir(),
                "Output directory is not a regular directory: {:?}",
                output_directory
            );
            remove_dir_all(&output_directory).with_context(|| {
                format!("Failed to clear output directory {:?}", output_directory)
            })?;
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => {
            return Err(err).with_context(|| {
                format!("Failed to inspect output directory {:?}", output_directory)
            });
        }
    }

    let mut current = base_canon.clone();
    for component in Path::new(configured).components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                ensure!(
                    !meta.file_type().is_symlink() && meta.file_type().is_dir(),
                    "Output directory component is not a regular directory: {:?}",
                    current
                );
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                match fs::create_dir(&current) {
                    Ok(()) => {}
                    Err(create_err)
                        if create_err.kind()
                            == std::io::ErrorKind::AlreadyExists =>
                    {
                        let meta =
                            fs::symlink_metadata(&current).with_context(|| {
                                format!(
                                    "Failed to inspect output directory {:?}",
                                    current
                                )
                            })?;
                        ensure!(
                            !meta.file_type().is_symlink()
                                && meta.file_type().is_dir(),
                            "Output directory component is not a regular directory: {:?}",
                            current
                        );
                    }
                    Err(create_err) => {
                        return Err(create_err).with_context(|| {
                            format!(
                                "Failed to create output directory {:?}",
                                current
                            )
                        });
                    }
                }
            }
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("Failed to inspect output directory {:?}", current)
                });
            }
        }
    }

    let created_canon = current.canonicalize().with_context(|| {
        format!("Failed to canonicalize output directory {:?}", current)
    })?;
    ensure!(
        created_canon.starts_with(&base_canon) && created_canon != base_canon,
        "Output directory escapes base directory: {:?}",
        configured
    );
    Ok(created_canon)
}

fn parse_render_context_bounded(
    reader: impl Read,
    max_bytes: u64,
) -> anyhow::Result<RenderContext> {
    let mut buf = Vec::new();
    reader
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .context("Reading stdin")?;
    ensure!(
        (buf.len() as u64) <= max_bytes,
        "Renderer stdin JSON exceeds maximum size of {max_bytes} bytes"
    );
    RenderContext::from_json(buf.as_slice()).context("Parsing stdin")
}

fn main() -> anyhow::Result<()> {
    pretty_env_logger::init();

    let context = parse_render_context_bounded(stdin(), MAX_STDIN_JSON_BYTES)?;

    let config: Config = context
        .config
        .get("output.exerciser")
        .context("Parsing configuration")?
        .context("Missing output.exerciser configuration")?;

    let cwd = std::env::current_dir().context("Determining current directory")?;
    let output_directory = prepare_output_directory(&cwd, &config.output_directory)?;

    process_all(&context.book, &output_directory)?;

    Ok(())
}

fn chapter_output_dir(
    output_directory: &Path,
    chapter_path: &Path,
) -> anyhow::Result<PathBuf> {
    let chapter_str = chapter_path.to_str().with_context(|| {
        format!("Chapter path is not valid UTF-8: {:?}", chapter_path)
    })?;
    ensure!(
        !has_forbidden_control_char(chapter_str)
            && !chapter_str.contains('\\')
            && !chapter_str.contains(':')
            && chapter_path.components().all(|c| matches!(c, Component::Normal(_))),
        "Invalid chapter path: {:?}",
        chapter_path
    );
    let stem = chapter_path
        .file_stem()
        .with_context(|| format!("Chapter {:?} has no file stem", chapter_path))?;
    let stem_str = stem.to_str().with_context(|| {
        format!("Chapter output directory name is not valid UTF-8: {:?}", stem)
    })?;
    let mut components = Path::new(stem_str).components();
    ensure!(
        !has_forbidden_control_char(stem_str)
            && !stem_str.contains('\\')
            && !stem_str.contains('/')
            && !stem_str.contains(':')
            && matches!(
                (components.next(), components.next()),
                (Some(Component::Normal(_)), None)
            ),
        "Invalid chapter output directory name: {:?}",
        stem
    );
    Ok(output_directory.join(stem_str))
}

fn process_all(book: &Book, output_directory: &Path) -> anyhow::Result<()> {
    process_all_with_limit(book, output_directory, MAX_EXTRACTED_FILES)
}

fn process_all_with_limit(
    book: &Book,
    output_directory: &Path,
    max_files: usize,
) -> anyhow::Result<()> {
    let mut remaining_files = max_files;
    for item in book.iter() {
        if let BookItem::Chapter(chapter) = item {
            trace!("Chapter {:?} / {:?}", chapter.path, chapter.source_path);
            if let Some(chapter_path) = &chapter.path {
                // Put the exercises in a subdirectory named after the chapter file,
                // without its parent directories.
                let chapter_output_directory =
                    chapter_output_dir(output_directory, chapter_path)?;
                process_with_limit(
                    &chapter_output_directory,
                    &chapter.content,
                    &mut remaining_files,
                )?;
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdbook_renderer::book::Chapter;

    #[test]
    fn resolves_normal_chapter_output_dir() {
        let root = Path::new("exercises");
        assert_eq!(
            chapter_output_dir(root, Path::new("day-1/exercise.md")).unwrap(),
            PathBuf::from("exercises/exercise")
        );
    }

    #[test]
    fn rejects_traversal_and_control_char_chapter_stems() {
        let root = Path::new("exercises");
        for bad in [
            "...md",
            "dir/...md",
            "..md",
            "..",
            ".",
            r"..\escape.md",
            r"dir/..\escape.md",
            "C:escape.md",
            "bad\nname.md",
            "bad\rname.md",
            "bad\x1bname.md",
            "bad\u{2028}name.md",
            "bad\u{2029}name.md",
        ] {
            assert!(
                chapter_output_dir(root, Path::new(bad)).is_err(),
                "expected {bad:?} to be rejected"
            );
        }
    }

    #[test]
    fn validates_configured_output_directory() {
        let base = std::env::temp_dir()
            .join(format!("mdbook-exerciser-outdir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let base_canon = base.canonicalize().unwrap();

        assert_eq!(
            resolve_output_directory(&base, "comprehensive-rust-exercises").unwrap(),
            base_canon.join("comprehensive-rust-exercises")
        );
        for bad in [
            "",
            ".",
            "..",
            "../escape",
            "/tmp/evil",
            "sub/..",
            "sub/./child",
            "sub//child",
            "sub/",
            "./sub",
            r"..\escape",
            r"sub\..\escape",
            "C:escape",
            "out\ndir",
            "out\rdir",
            "out\x1bdir",
            "out\u{2028}dir",
            "out\u{2029}dir",
        ] {
            assert!(
                resolve_output_directory(&base, bad).is_err(),
                "expected {bad:?} to be rejected"
            );
        }

        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn prepares_and_clears_output_directory_safely() {
        let base = std::env::temp_dir()
            .join(format!("mdbook-exerciser-prep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let created = prepare_output_directory(&base, "nested/exercises").unwrap();
        assert!(created.is_dir());
        fs::write(created.join("stale.txt"), "old").unwrap();

        let recreated = prepare_output_directory(&base, "nested/exercises").unwrap();
        assert_eq!(recreated, created);
        assert!(!recreated.join("stale.txt").exists());

        // Reject when target path is a regular file.
        fs::write(base.join("not-a-dir"), "file").unwrap();
        assert!(prepare_output_directory(&base, "not-a-dir").is_err());

        fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_configured_output_directory() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir()
            .join(format!("mdbook-exerciser-outlink-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let outside = base.join("outside");
        let work = base.join("work");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("keep.txt"), "keep").unwrap();
        fs::create_dir_all(&work).unwrap();
        symlink(&outside, work.join("linked")).unwrap();

        assert!(resolve_output_directory(&work, "linked").is_err());
        assert!(resolve_output_directory(&work, "linked/child").is_err());
        assert!(prepare_output_directory(&work, "linked").is_err());
        assert!(prepare_output_directory(&work, "linked/child").is_err());
        assert_eq!(fs::read_to_string(outside.join("keep.txt")).unwrap(), "keep");

        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn enforces_total_extracted_file_limit_across_book_chapters() {
        let base = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("mdbook-exerciser-booklimit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        let mut book = Book::new();
        book.items.push(BookItem::Chapter(Chapter::new(
            "Ch1",
            "<!-- File a.rs -->\n\n```rust\nfn a() {}\n```\n".into(),
            "ch1.md",
            vec![],
        )));
        book.items.push(BookItem::Chapter(Chapter::new(
            "Ch2",
            "<!-- File b.rs -->\n\n```rust\nfn b() {}\n```\n".into(),
            "ch2.md",
            vec![],
        )));
        book.items.push(BookItem::Chapter(Chapter::new(
            "Ch3",
            "<!-- File c.rs -->\n\n```rust\nfn c() {}\n```\n".into(),
            "ch3.md",
            vec![],
        )));

        let err = process_all_with_limit(&book, &base, 2).unwrap_err();
        assert!(format!("{err:#}").contains("exceeds maximum"));
        assert!(base.join("ch1/a.rs").exists());
        assert!(base.join("ch2/b.rs").exists());
        assert!(!base.join("ch3/c.rs").exists());

        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn rejects_oversized_render_context_json() {
        let oversized = vec![b' '; 129];
        let err =
            parse_render_context_bounded(oversized.as_slice(), 128).unwrap_err();
        assert!(format!("{err:#}").contains("exceeds maximum size"));
    }

    #[test]
    fn parses_bounded_render_context_json() {
        let valid = r#"{"version":"0.5.3","root":".","book":{"items":[]},"config":{"book":{}},"destination":"book"}"#;
        let ctx = parse_render_context_bounded(valid.as_bytes(), valid.len() as u64)
            .unwrap();
        assert!(ctx.book.items.is_empty());
    }
}
