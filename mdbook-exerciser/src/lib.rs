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
use log::{info, trace};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

const FILENAME_START: &str = "<!-- File ";
const FILENAME_END: &str = " -->";

/// Maximum number of slash-separated path components in an extracted filename.
pub const MAX_PATH_COMPONENTS: usize = 32;

/// Maximum number of files extracted across a book.
pub const MAX_EXTRACTED_FILES: usize = 10_000;

fn validate_filename(filename: &str) -> anyhow::Result<()> {
    ensure!(
        !filename.is_empty()
            && !filename.contains("-->")
            && !filename.contains('\\')
            && !filename.contains(':')
            && !filename
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')),
        "Invalid output filename: {filename:?}"
    );
    let mut component_count = 0usize;
    for segment in filename.split('/') {
        component_count += 1;
        ensure!(
            component_count <= MAX_PATH_COMPONENTS,
            "Output filename exceeds maximum of {MAX_PATH_COMPONENTS} path components: {filename:?}"
        );
        ensure!(
            !segment.is_empty() && segment != "." && segment != "..",
            "Invalid output filename: {filename:?}"
        );
    }
    ensure!(
        Path::new(filename).components().all(|c| matches!(c, Component::Normal(_))),
        "Invalid output filename: {filename:?}"
    );
    Ok(())
}

fn ensure_single_dir(path: &Path) -> anyhow::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                !meta.file_type().is_symlink(),
                "Output directory is a symlink: {path:?}"
            );
            ensure!(
                meta.file_type().is_dir(),
                "Output directory path is not a directory: {path:?}"
            );
            Ok(())
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            match fs::create_dir(path) {
                Ok(()) => Ok(()),
                Err(create_err)
                    if create_err.kind() == std::io::ErrorKind::AlreadyExists =>
                {
                    let meta = fs::symlink_metadata(path).with_context(|| {
                        format!("Failed to inspect output directory {path:?}")
                    })?;
                    ensure!(
                        !meta.file_type().is_symlink() && meta.file_type().is_dir(),
                        "Output directory is not a regular directory: {path:?}"
                    );
                    Ok(())
                }
                Err(create_err) => Err(create_err).with_context(|| {
                    format!("Failed to create output directory {path:?}")
                }),
            }
        }
        Err(err) => Err(err)
            .with_context(|| format!("Failed to inspect output directory {path:?}")),
    }
}

fn ensure_output_directory(output_directory: &Path) -> anyhow::Result<PathBuf> {
    ensure!(
        !output_directory.as_os_str().is_empty(),
        "Output directory path must not be empty"
    );
    let mut current = PathBuf::new();
    let mut saw_normal = false;
    let mut components = output_directory.components().peekable();
    while let Some(component) = components.next() {
        match component {
            Component::Prefix(prefix) => {
                ensure!(
                    matches!(components.peek(), Some(Component::RootDir)),
                    "Drive-relative output directory is not allowed: {output_directory:?}"
                );
                current.push(prefix.as_os_str());
            }
            Component::RootDir => current.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                anyhow::bail!(
                    "Output directory must not contain parent traversal: {output_directory:?}"
                );
            }
            Component::Normal(part) => {
                saw_normal = true;
                current.push(part);
                #[cfg(target_os = "macos")]
                if let Some(canonical_prefix) =
                    resolve_macos_system_symlink(&current)
                {
                    current = canonical_prefix;
                }
                ensure_single_dir(&current)?;
            }
        }
    }
    ensure!(saw_normal, "Output directory must specify a target directory");
    current.canonicalize().with_context(|| {
        format!("Failed to canonicalize output directory {output_directory:?}")
    })
}

#[cfg(target_os = "macos")]
fn resolve_macos_system_symlink(path: &Path) -> Option<PathBuf> {
    for (link, target, resolved) in [
        ("/var", "private/var", "/private/var"),
        ("/tmp", "private/tmp", "/private/tmp"),
    ] {
        if path == Path::new(link)
            && fs::read_link(path).ok().as_deref() == Some(Path::new(target))
        {
            return Some(PathBuf::from(resolved));
        }
    }
    None
}

pub fn process(output_directory: &Path, input_contents: &str) -> anyhow::Result<()> {
    let mut remaining_files = MAX_EXTRACTED_FILES;
    process_with_limit(output_directory, input_contents, &mut remaining_files)
}

pub fn process_with_limit(
    output_directory: &Path,
    input_contents: &str,
    remaining_files: &mut usize,
) -> anyhow::Result<()> {
    let parser = Parser::new(input_contents);

    // Find a specially-formatted comment followed by a code block, and then call
    // `write_output` with the contents of the code block, to write to a file
    // named by the comment. Code blocks without matching comments will be
    // ignored, as will comments which are not followed by a code block.
    let mut next_filename: Option<String> = None;
    let mut current_file: Option<File> = None;
    for event in parser {
        trace!("{:?}", event);
        match event {
            Event::Html(html) => {
                let html = html.trim();
                if let Some(filename) = html
                    .strip_prefix(FILENAME_START)
                    .and_then(|s| s.strip_suffix(FILENAME_END))
                {
                    next_filename = Some(filename.to_string());
                    info!("Next file: {:?}:", next_filename);
                }
            }
            Event::Start(Tag::CodeBlock(x)) => {
                info!("Start {:?}", x);
                if let Some(filename) = next_filename.take() {
                    validate_filename(&filename)?;
                    *remaining_files =
                        remaining_files.checked_sub(1).ok_or_else(|| {
                            anyhow::anyhow!(
                                "Extracted file count exceeds maximum of {MAX_EXTRACTED_FILES}"
                            )
                        })?;

                    let root = ensure_output_directory(output_directory)?;
                    let full_filename = root.join(&filename);
                    info!("Opening {:?}", full_filename);
                    if let Some(directory) = Path::new(&filename).parent() {
                        let mut current = root.clone();
                        for component in directory.components() {
                            current.push(component.as_os_str());
                            ensure_single_dir(&current)?;
                        }
                        ensure!(
                            current.canonicalize()?.starts_with(&root),
                            "Output directory escapes root"
                        );
                    }
                    match fs::symlink_metadata(&full_filename) {
                        Ok(meta) => {
                            ensure!(
                                !meta.file_type().is_symlink(),
                                "Output file is a symlink: {full_filename:?}"
                            );
                            ensure!(
                                meta.file_type().is_file(),
                                "Output file path is not a regular file: {full_filename:?}"
                            );
                        }
                        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                        Err(err) => {
                            return Err(err).with_context(|| {
                                format!(
                                    "Failed to inspect output file {full_filename:?}"
                                )
                            });
                        }
                    }
                    let file = File::create(&full_filename)?;
                    let post_meta = file.metadata().with_context(|| {
                        format!(
                            "Failed to inspect opened output file {full_filename:?}"
                        )
                    })?;
                    ensure!(
                        post_meta.file_type().is_file(),
                        "Opened output file is not a regular file: {full_filename:?}"
                    );
                    current_file = Some(file);
                }
            }
            Event::Text(text) => {
                info!("Text: {:?}", text);
                if let Some(output_file) = &mut current_file {
                    output_file.write_all(text.as_bytes())?;
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                info!("End");
                current_file = None;
            }
            _ => {}
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canonical_temp_dir() -> PathBuf {
        std::env::temp_dir().canonicalize().unwrap()
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn allows_macos_system_temp_symlink_but_still_rejects_descendant_symlink() {
        let base = std::env::temp_dir()
            .join(format!("mdbook-exerciser-macos-tmp-{}", std::process::id()));
        let outside = std::env::temp_dir()
            .join(format!("mdbook-exerciser-macos-out-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&outside).unwrap();

        let input = "<!-- File a.rs -->\n\n```rust\nfn main() {}\n```\n";
        let ok_dir = base.join("chapter");
        assert!(process(&ok_dir, input).is_ok());
        assert!(ok_dir.join("a.rs").is_file());

        let link = base.join("linked_parent");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(process(&link.join("chapter"), input).is_err());
        assert!(!outside.join("chapter").exists());

        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&outside);
    }

    #[test]
    fn rejects_paths_outside_output_directory() {
        let root = canonical_temp_dir()
            .join(format!("mdbook-exerciser-{}", std::process::id()));
        for filename in [
            "",
            ".",
            "..",
            "../outside",
            "/tmp/outside",
            "dir/",
            "dir\\",
            r"..\outside.rs",
            r"dir\..\outside.rs",
            "C:outside.rs",
            "nested/file.rs:stream",
            "a/./b.rs",
            "a//b.rs",
            "a/b-->c.rs",
            "a\nb.rs",
            "a\rb.rs",
            "a\x1b.rs",
            "a\0b.rs",
            "a\u{2028}b.rs",
            "a\u{2029}b.rs",
        ] {
            assert!(
                validate_filename(filename).is_err(),
                "expected validate_filename({filename:?}) to fail"
            );
            let input = format!("<!-- File {filename} -->\n\n```text\nhello\n```\n");
            assert!(
                process(&root, &input).is_err()
                    || filename.contains("-->")
                    || filename.contains('\n'),
                "expected process with {filename:?} to fail"
            );
        }
        // Directly verify HTML comment containing embedded `-->` or control chars
        // passed through validate_filename fails closed.
        let deep_ok = vec!["d"; MAX_PATH_COMPONENTS].join("/");
        assert!(validate_filename(&deep_ok).is_ok());
        let deep_too_many = vec!["d"; MAX_PATH_COMPONENTS + 1].join("/");
        assert!(validate_filename(&deep_too_many).is_err());
        let deep_input =
            format!("<!-- File {deep_too_many} -->\n\n```text\nhello\n```\n");
        assert!(process(&root, &deep_input).is_err());
    }

    #[test]
    fn writes_nested_output() {
        let root = canonical_temp_dir()
            .join(format!("mdbook-exerciser-valid-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        process(&root, "<!-- File nested/example.rs -->\n\n```rust\nhello\n```\n")
            .unwrap();
        assert_eq!(
            fs::read_to_string(root.join("nested/example.rs")).unwrap(),
            "hello\n"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn enforces_max_extracted_files_limit() {
        let root = canonical_temp_dir()
            .join(format!("mdbook-exerciser-limit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let input = "\
<!-- File a.rs -->

```rust
fn a() {}
```

<!-- File b.rs -->

```rust
fn b() {}
```

<!-- File c.rs -->

```rust
fn c() {}
```
";
        let mut remaining = 2usize;
        let err = process_with_limit(&root, input, &mut remaining).unwrap_err();
        assert!(format!("{err:#}").contains("exceeds maximum"));
        assert!(root.join("a.rs").exists());
        assert!(root.join("b.rs").exists());
        assert!(!root.join("c.rs").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_output_directory() {
        use std::os::unix::fs::symlink;
        let parent = canonical_temp_dir()
            .join(format!("mdbook-exerciser-root-{}", std::process::id()));
        let _ = fs::remove_dir_all(&parent);
        let target = parent.join("target");
        fs::create_dir_all(&target).unwrap();
        let root = parent.join("chapter");
        symlink(&target, &root).unwrap();
        assert!(
            process(&root, "<!-- File test -->\n\n```text\nhello\n```\n").is_err()
        );
        fs::remove_dir_all(parent).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_ancestor_of_output_directory() {
        use std::os::unix::fs::symlink;
        let parent = canonical_temp_dir()
            .join(format!("mdbook-exerciser-ancestor-{}", std::process::id()));
        let _ = fs::remove_dir_all(&parent);
        let outside = parent.join("outside");
        fs::create_dir_all(&outside).unwrap();
        let linked_ancestor = parent.join("linked_ancestor");
        symlink(&outside, &linked_ancestor).unwrap();
        let chapter_dir = linked_ancestor.join("sub/chapter");

        assert!(
            process(&chapter_dir, "<!-- File test.rs -->\n\n```rust\nhi\n```\n")
                .is_err()
        );
        assert!(!outside.join("sub").exists());
        fs::remove_dir_all(parent).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_output_file() {
        use std::os::unix::fs::symlink;
        let root = canonical_temp_dir()
            .join(format!("mdbook-exerciser-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let target = root.join("target");
        fs::write(&target, "original").unwrap();
        symlink(&target, root.join("link")).unwrap();
        assert!(
            process(&root, "<!-- File link -->\n\n```text\nchanged\n```\n").is_err()
        );
        assert_eq!(fs::read_to_string(&target).unwrap(), "original");
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_nested_symlinked_directory() {
        use std::os::unix::fs::symlink;
        let parent = canonical_temp_dir()
            .join(format!("mdbook-exerciser-nested-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&parent);
        let outside = parent.join("outside");
        let root = parent.join("root");
        fs::create_dir_all(&outside).unwrap();
        fs::create_dir_all(&root).unwrap();
        symlink(&outside, root.join("nested")).unwrap();
        assert!(
            process(&root, "<!-- File nested/escape.rs -->\n\n```rust\nhi\n```\n")
                .is_err()
        );
        assert!(!outside.join("escape.rs").exists());
        fs::remove_dir_all(parent).unwrap();
    }
}
