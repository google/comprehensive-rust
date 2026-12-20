// Copyright 2024 Google LLC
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
use mdbook_course::course::Courses;
use mdbook_course::markdown::sanitize_inline_text;
use mdbook_driver::MDBook;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_SLIDE_FILE_BYTES: u64 = 4 * 1024 * 1024;

fn resolve_source_path(src_root: &Path, path: &Path) -> anyhow::Result<PathBuf> {
    ensure!(
        !path.as_os_str().is_empty()
            && path.components().all(|c| matches!(c, Component::Normal(_))),
        "Invalid slide source path: {:?}",
        path
    );
    let mut current = src_root.to_path_buf();
    let mut final_meta = None;
    for component in path.components() {
        current.push(component.as_os_str());
        let meta = fs::symlink_metadata(&current).with_context(|| {
            format!("Unable to inspect slide source path {:?}", path)
        })?;
        ensure!(
            !meta.file_type().is_symlink(),
            "Slide source path must not traverse symlinks: {:?}",
            path
        );
        final_meta = Some(meta);
    }
    let final_meta = final_meta
        .with_context(|| format!("Invalid slide source path {:?}", path))?;
    ensure!(
        final_meta.file_type().is_file(),
        "Slide source path is not a regular file: {:?}",
        path
    );
    let candidate = current.canonicalize().with_context(|| {
        format!("Unable to resolve slide source path {:?}", path)
    })?;
    ensure!(
        candidate.starts_with(src_root),
        "Slide source path escapes src/: {:?}",
        path
    );
    Ok(candidate)
}

fn validate_src_dir(src_path: &Path) -> anyhow::Result<PathBuf> {
    let meta = fs::symlink_metadata(src_path).with_context(|| {
        format!("Unable to inspect src directory {:?}", src_path)
    })?;
    ensure!(
        !meta.file_type().is_symlink() && meta.file_type().is_dir(),
        "src directory must be a regular directory, not a symbolic link: {:?}",
        src_path
    );
    src_path.canonicalize().with_context(|| {
        format!("Unable to canonicalize src directory {:?}", src_path)
    })
}

fn read_source_file(
    src_root: &Path,
    path: &Path,
    max_bytes: u64,
) -> anyhow::Result<String> {
    let resolved = resolve_source_path(src_root, path)?;
    let pre_meta = fs::symlink_metadata(&resolved).with_context(|| {
        format!("Unable to inspect slide source file {:?}", resolved)
    })?;
    ensure!(
        !pre_meta.file_type().is_symlink() && pre_meta.file_type().is_file(),
        "Slide source path is not a regular file: {:?}",
        path
    );
    let file = File::open(&resolved).with_context(|| {
        format!("Unable to open slide source file {:?}", resolved)
    })?;
    let meta = file.metadata().with_context(|| {
        format!("Unable to stat slide source file {:?}", resolved)
    })?;
    ensure!(meta.is_file(), "Slide source path is not a regular file: {:?}", path);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            pre_meta.dev() == meta.dev() && pre_meta.ino() == meta.ino(),
            "Slide source file changed while opening: {:?}",
            path
        );
    }
    ensure!(
        meta.len() <= max_bytes,
        "Slide source file {:?} exceeds maximum size of {} bytes",
        path,
        max_bytes
    );
    let mut buf = Vec::new();
    file.take(max_bytes.saturating_add(1)).read_to_end(&mut buf).with_context(
        || format!("Unable to read slide source file {:?}", resolved),
    )?;
    ensure!(
        (buf.len() as u64) <= max_bytes,
        "Slide source file {:?} exceeds maximum size of {} bytes",
        path,
        max_bytes
    );
    String::from_utf8(buf).with_context(|| {
        format!("Slide source file {:?} is not valid UTF-8", resolved)
    })
}

fn format_heading(kind: &str, name: &str) -> String {
    format!("# {kind}: {}", sanitize_inline_text(name))
}

fn main() {
    pretty_env_logger::init();
    let root_dir = ".";
    let mdbook = MDBook::load(root_dir).expect("Unable to load the book");
    let src_dir =
        validate_src_dir(&mdbook.source_dir()).expect("Invalid src directory");
    let (courses, _) = Courses::extract_structure(mdbook.book)
        .expect("Unable to extract course structure");
    for course in &courses {
        println!("{}", format_heading("COURSE", &course.name));
        for session in course {
            println!("{}", format_heading("SESSION", &session.name));
            for segment in session {
                println!("{}", format_heading("SEGMENT", &segment.name));
                for slide in segment {
                    println!("{}", format_heading("SLIDE", &slide.name));
                    for path in &slide.source_paths {
                        let content =
                            read_source_file(&src_dir, path, MAX_SLIDE_FILE_BYTES)
                                .expect("Invalid slide source file");
                        println!("{}", content);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_escaping_slide_source_paths() {
        let base = std::env::temp_dir()
            .join(format!("mdbook-course-src-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("ok.md"), "# ok").unwrap();
        fs::write(base.join("secret.md"), "# secret").unwrap();
        let src_canon = src.canonicalize().unwrap();

        assert_eq!(
            resolve_source_path(&src_canon, Path::new("ok.md")).unwrap(),
            src_canon.join("ok.md")
        );
        assert!(resolve_source_path(&src_canon, Path::new("../secret.md")).is_err());
        assert!(resolve_source_path(&src_canon, Path::new("/etc/hosts")).is_err());

        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn rejects_oversized_slide_files() {
        let base = std::env::temp_dir()
            .join(format!("mdbook-course-size-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("ok.md"), "hello").unwrap();
        fs::write(src.join("big.md"), "x".repeat(128)).unwrap();
        let src_canon = src.canonicalize().unwrap();

        assert_eq!(
            read_source_file(&src_canon, Path::new("ok.md"), 64).unwrap(),
            "hello"
        );
        assert!(read_source_file(&src_canon, Path::new("big.md"), 64).is_err());

        fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_slide_files_and_dirs() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir()
            .join(format!("mdbook-course-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        let sub = src.join("sub");
        fs::create_dir_all(&sub).unwrap();
        fs::write(sub.join("real.md"), "# real").unwrap();
        symlink(sub.join("real.md"), src.join("link.md")).unwrap();
        symlink(&sub, src.join("linked_dir")).unwrap();
        let src_canon = src.canonicalize().unwrap();

        assert!(resolve_source_path(&src_canon, Path::new("link.md")).is_err());
        assert!(
            resolve_source_path(&src_canon, Path::new("linked_dir/real.md"))
                .is_err()
        );

        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn heading_formatter_sanitizes_control_chars_and_newlines() {
        assert_eq!(
            format_heading("SLIDE", "Title\r\n# Injected\x1b[31m\0"),
            "# SLIDE: Title # Injected[31m"
        );
    }

    #[cfg(unix)]
    #[test]
    fn validate_src_dir_rejects_symlink_and_accepts_regular_dir() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir()
            .join(format!("mdbook-course-srcdir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let real = base.join("real");
        fs::create_dir_all(&real).unwrap();
        let linked = base.join("linked");
        symlink(&real, &linked).unwrap();

        assert_eq!(validate_src_dir(&real).unwrap(), real.canonicalize().unwrap());
        assert!(validate_src_dir(&linked).is_err());

        fs::remove_dir_all(&base).unwrap();
    }
}
