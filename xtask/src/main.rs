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

//! This binary allows us to execute tasks within the project by running
//! `cargo xtask <task>`. It can thus be used as a task automation tool.
//! For example instead of repeatedly running `cargo install` from the CLI
//! to install all the necessary tools for the project we can just run
//! `cargo xtask install-tools` and the logic defined here will install
//! the tools.

use anyhow::{Context, Result, anyhow, ensure};
use clap::{Parser, Subcommand};
use std::ffi::OsString;
use std::fs::{File, OpenOptions};
use std::io::Read;
#[cfg(unix)]
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::{env, fs};
use walkdir::WalkDir;

const MAX_HTML_SLIDE_BYTES: u64 = 8 * 1024 * 1024;

fn main() -> Result<()> {
    execute_task()
}

#[derive(Parser)]
#[command(
    about = "Binary for executing tasks within the Comprehensive Rust project"
)]
struct Cli {
    /// The task to execute
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Installs the tools the project depends on.
    InstallTools,
    /// Runs the web driver tests in the tests directory.
    WebTests {
        /// Optional 'book html' directory - if set, will also refresh the list
        /// of slides used by slide size test.
        #[arg(short, long)]
        dir: Option<PathBuf>,
    },
    /// (Re)creates the slides.list.ts file based on the given book html
    /// directory.
    CreateSlideList {
        /// The book html directory
        #[arg(short, long)]
        dir: PathBuf,
    },
    /// Tests all included Rust snippets.
    RustTests,
    /// Starts a web server with the course.
    Serve {
        /// ISO 639 language code (e.g. da for the Danish translation).
        #[arg(short, long)]
        language: Option<String>,

        /// Directory to place the build. If not provided, defaults to the book/
        /// directory (or the book/xx directory if a language is provided).
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Create a static version of the course.
    Build {
        /// ISO 639 language code (e.g. da for the Danish translation).
        #[arg(short, long)]
        language: Option<String>,

        /// Directory to place the build. If not provided, defaults to the book/
        /// directory (or the book/xx directory if a language is provided).
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn execute_task() -> Result<()> {
    let cli = Cli::parse();
    match cli.task {
        Task::InstallTools => install_tools(),
        Task::WebTests { dir } => run_web_tests(dir),
        Task::CreateSlideList { dir } => create_slide_list(dir),
        Task::RustTests => run_rust_tests(),
        Task::Serve { language, output } => start_web_server(language, output),
        Task::Build { language, output } => build(language, output),
    }
}

/// Executes a command and returns an error if it fails.
fn run_command(cmd: &mut Command) -> Result<()> {
    let command_display = format!("{cmd:?}");
    println!("> {command_display}");
    let status = cmd
        .status()
        .with_context(|| format!("Failed to execute command: {command_display}"))?;
    if !status.success() {
        let exit_description = if let Some(code) = status.code() {
            format!("exited with status code: {}", code)
        } else {
            "was terminated by a signal".to_string()
        };
        return Err(anyhow!("Command `{command_display}` {exit_description}"));
    }
    Ok(())
}

#[cfg(not(unix))]
#[allow(clippy::permissions_set_readonly_false)]
fn clear_readonly(path: &Path) {
    // On Windows/non-Unix, `set_readonly(false)` only clears the read-only
    // attribute and does not grant world-write permissions.
    if let Ok(meta) = fs::metadata(path) {
        let mut perms = meta.permissions();
        if perms.readonly() {
            perms.set_readonly(false);
            let _ = fs::set_permissions(path, perms);
        }
    }
}

struct TempFileGuard(Option<PathBuf>);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            #[cfg(not(unix))]
            clear_readonly(&path);
            let _ = fs::remove_file(path);
        }
    }
}

/// Atomically copy `src` to `dest` via a sibling temporary file.
///
/// This is unlike [`fs::copy`] which fails if `dest` exists and is a
/// read-only file. Bazel creates read-only files in `bazel-bin/`.
fn copy(src: &Path, dest: &Path) -> Result<u64> {
    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    let mut src_file = File::open(src)
        .with_context(|| format!("Failed to open source {}", src.display()))?;
    let src_meta = src_file
        .metadata()
        .with_context(|| format!("Failed to inspect source {}", src.display()))?;
    ensure!(
        src_meta.file_type().is_file(),
        "Source path is not a regular file: {}",
        src.display()
    );

    let parent = dest.parent().ok_or_else(|| {
        anyhow!("Destination path has no parent directory: {}", dest.display())
    })?;
    let file_name = dest.file_name().ok_or_else(|| {
        anyhow!("Invalid destination filename: {}", dest.display())
    })?;
    if !parent.as_os_str().is_empty() {
        fs::create_dir_all(parent).with_context(|| {
            format!("Failed to create destination directory {}", parent.display())
        })?;
    }

    let mut tmp = None;
    for _ in 0..64 {
        let counter = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let mut tmp_name = OsString::from(".");
        tmp_name.push(file_name);
        tmp_name.push(format!(".{}.{counter}.tmp", std::process::id()));
        let candidate = parent.join(tmp_name);
        match OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(file) => {
                tmp = Some((file, candidate));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(e).with_context(|| {
                    format!(
                        "Failed to create temporary file in {}",
                        parent.display()
                    )
                });
            }
        }
    }
    let (tmp_file, tmp_path) = tmp.ok_or_else(|| {
        anyhow!("Failed to allocate temporary file in {}", parent.display())
    })?;
    let mut guard = TempFileGuard(Some(tmp_path.clone()));

    let len = {
        let mut tmp_file = tmp_file;
        let len =
            std::io::copy(&mut src_file, &mut tmp_file).with_context(|| {
                format!("Failed to copy {} to {}", src.display(), dest.display())
            })?;
        tmp_file.set_permissions(src_meta.permissions()).with_context(|| {
            format!("Failed to set permissions on {}", tmp_path.display())
        })?;
        len
    };

    #[cfg(unix)]
    {
        fs::rename(&tmp_path, dest).with_context(|| {
            format!(
                "Failed to replace {} with {}",
                dest.display(),
                tmp_path.display()
            )
        })?;
    }
    #[cfg(not(unix))]
    {
        if let Err(err) = fs::rename(&tmp_path, dest) {
            if dest.exists() {
                clear_readonly(dest);
                fs::remove_file(dest).with_context(|| {
                    format!("Failed to remove existing {}", dest.display())
                })?;
                fs::rename(&tmp_path, dest).with_context(|| {
                    format!(
                        "Failed to replace {} with {}",
                        dest.display(),
                        tmp_path.display()
                    )
                })?;
            } else {
                return Err(err).with_context(|| {
                    format!(
                        "Failed to replace {} with {}",
                        dest.display(),
                        tmp_path.display()
                    )
                });
            }
        }
    }

    guard.0 = None;
    Ok(len)
}

fn install_tools() -> Result<()> {
    println!("Installing project tools...");

    // Install local and external tools from the workspace by building
    // them with Bazel.
    let workspace_dir = Path::new(env!("CARGO_WORKSPACE_DIR"));

    let bazel_tools = [
        ("//mdbook-course", "mdbook-course"),
        ("//mdbook-exerciser", "mdbook-exerciser"),
        ("@binaries//:i18n-report__i18n-report", "i18n-report"),
        ("@binaries//:mdbook-i18n-helpers__mdbook-gettext", "mdbook-gettext"),
        ("@binaries//:mdbook-i18n-helpers__mdbook-xgettext", "mdbook-xgettext"),
        ("@binaries//:mdbook-linkcheck2__mdbook-linkcheck2", "mdbook-linkcheck2"),
        ("@binaries//:mdbook-pandoc__mdbook-pandoc", "mdbook-pandoc"),
        ("@binaries//:mdbook__mdbook", "mdbook"),
        ("@svgbob//:mdbook-svgbob__mdbook-svgbob", "mdbook-svgbob"),
    ];

    let mut cmd = Command::new("bazel");
    cmd.arg("build").arg("--");
    for (target, _) in &bazel_tools {
        cmd.arg(target);
    }
    cmd.current_dir(workspace_dir);
    run_command(&mut cmd)?;

    // Copy compiled tools to ~/.cargo/bin, the same way `cargo
    // install` would.
    let bin_dir =
        resolve_cargo_bin_dir(env::var("CARGO_HOME"), std::env::home_dir())?;
    fs::create_dir_all(&bin_dir).with_context(|| {
        format!("Failed to create tool directory {}", bin_dir.display())
    })?;

    for (target, name) in bazel_tools {
        let src = get_bazel_output_path(target)?;
        let dest = bin_dir.join(format!("{name}{}", env::consts::EXE_SUFFIX));
        copy(&src, &dest)?;
    }

    // Uninstall original linkcheck if currently installed (see issue no 2773)
    uninstall_mdbook_linkcheck()?;

    Ok(())
}

fn uninstall_mdbook_linkcheck() -> Result<()> {
    println!("Uninstalling old mdbook-linkcheck if installed...");
    let output = Command::new(env!("CARGO"))
        .args(["uninstall", "--", "mdbook-linkcheck"])
        .output()
        .context("Failed to execute `cargo uninstall mdbook-linkcheck`")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        // This specific error is OK, it just means the package wasn't installed.
        if !stderr.contains("did not match any packages") {
            return Err(anyhow!(
                "Failed to uninstall `mdbook-linkcheck`.\n--- stderr:\n{stderr}"
            ));
        }
        println!("mdbook-linkcheck not installed. Continuing...");
    }
    Ok(())
}

fn run_web_tests(dir: Option<PathBuf>) -> Result<()> {
    println!("Running web tests...");
    let workspace_dir = Path::new(env!("CARGO_WORKSPACE_DIR"));

    let absolute_dir = dir.map(|d| d.canonicalize()).transpose()?;

    if let Some(d) = &absolute_dir {
        println!("Refreshing slide lists...");
        create_slide_list(d.clone())?;
    }

    let tests_dir = workspace_dir.join("tests");
    let mut cmd = Command::new("npm");
    cmd.current_dir(tests_dir).arg("test");

    if let Some(d) = absolute_dir {
        cmd.env("TEST_BOOK_DIR", d);
    }
    run_command(&mut cmd)
}

// Creates a list of .html slides from the html directory containing the
// index.html to check the slides.
// - CI environment: Only modified files are listed
// - Otherwise: All existing html files
fn create_slide_list(html_directory: PathBuf) -> Result<()> {
    let workspace_dir = Path::new(env!("CARGO_WORKSPACE_DIR"));
    let tests_dir = workspace_dir.join("tests");

    // Check if the provided directory is correct
    if !html_directory.join("index.html").exists() {
        return Err(anyhow!(
            "Could not find index.html in {}. Please check if the correct directory is used (e.g. book/html).",
            html_directory.display()
        ));
    }
    let html_root = html_directory.canonicalize().with_context(|| {
        format!("Failed to canonicalize {}", html_directory.display())
    })?;

    // These special slides are not checked against the style guide
    let exclude_paths = [
        "exercise.html",
        "solution.html",
        "toc.html",
        "print.html",
        "404.html",
        "glossary.html",
        "index.html",
        "course-structure.html",
    ]
    .map(PathBuf::from);

    // Collect the files relevant for evaluation.
    // - CI environment variable is set: all modified markdown files in the src/
    //   directory
    // - all html files in the provided directory otherwise
    let candidate_slides: Vec<PathBuf> = if env::var("CI").is_ok() {
        println!("CI environment detected, checking only modified slides.");
        // GITHUB_BASE_REF is available in PRs. Default to 'main' for other CI
        // contexts.
        let base_ref = resolve_base_ref_env(env::var("GITHUB_BASE_REF"))?;
        let mut cmd = Command::new("git");
        cmd.current_dir(workspace_dir)
            .arg("diff")
            .arg("--name-only")
            .arg("-z")
            .arg(format!("{}...", base_ref))
            .arg("--")
            // Retrieve all modified files in the src directory.
            // Pathspec syntax: https://git-scm.com/docs/gitglossary#Documentation/gitglossary.txt-pathspec
            // `*` can match path separators, thus matches also files in
            // subdirectories
            .arg("src/*.md");
        println!("> {cmd:?}");
        let output = cmd.output().context("Failed to run git diff")?;
        anyhow::ensure!(output.status.success(), "git diff failed");
        String::from_utf8(output.stdout)?
            .split_terminator('\0')
            .filter_map(|line| {
                let path = Path::new(line);
                // We know the path starts with "src/" because of the pathspec in the
                // `git diff` command, and we need it relative to the html base
                // directory
                let stripped_path = path.strip_prefix("src").ok()?;
                if !stripped_path
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
                {
                    return None;
                }
                let mut html_path = stripped_path.to_path_buf();
                // replace the .md extension with .html
                html_path.set_extension("html");
                Some(html_path)
            })
            .collect()
    } else {
        println!("Local environment, checking all slides.");
        WalkDir::new(&html_root)
            .into_iter()
            .filter_map(|e| e.ok())
            // only regular files with .html extension (skip symlinks)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path().extension().is_some_and(|ext| ext == "html")
            })
            // relative path inside the html directory
            .map(|e| e.path().strip_prefix(&html_root).unwrap().to_path_buf())
            .collect()
    };
    // Filter the candidate slides
    let mut slides = Vec::new();
    for slide in candidate_slides {
        // Skip excluded files
        if exclude_paths.iter().any(|exclude_path| slide.ends_with(exclude_path)) {
            continue;
        }

        // Optimization: check if these are redirection html files and skip these
        let Some(content) =
            read_html_slide_bounded(&html_root, &slide, MAX_HTML_SLIDE_BYTES)?
        else {
            continue;
        };
        if content.contains("Redirecting to...") {
            continue;
        }
        slides.push(slide);
    }

    if env::var("CI").is_ok() {
        println!("The following slides have been modified and will be checked:");
        for slide in &slides {
            println!("{}", slide.display());
        }
    }

    // Write the file list into a .ts file that can be read by the JS based webtest
    let output_path = tests_dir.join("src").join("slides").join("slides.list.ts");
    let output_content = format_slide_list(&slides)?;

    fs::write(&output_path, output_content)
        .with_context(|| format!("Failed to write to {}", output_path.display()))?;

    Ok(())
}

fn escape_ts_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for unit in value.encode_utf16() {
        match unit {
            0x0022 => escaped.push_str("\\\""),
            0x005c => escaped.push_str("\\\\"),
            0x0020..=0x007e => escaped.push(char::from(unit as u8)),
            _ => escaped.push_str(&format!("\\u{unit:04x}")),
        }
    }
    escaped.push('"');
    escaped
}

fn format_slide_list(slides: &[PathBuf]) -> Result<String> {
    let mut output_content = "export const slides = [\n".to_string();
    for slide in slides {
        let mut parts = Vec::new();
        for component in slide.components() {
            match component {
                Component::Normal(c) => {
                    let s = c.to_str().ok_or_else(|| {
                        anyhow!("Slide path is not valid UTF-8: {slide:?}")
                    })?;
                    parts.push(s);
                }
                _ => {
                    return Err(anyhow!(
                        "Slide path contains unexpected component: {slide:?}"
                    ));
                }
            }
        }
        ensure!(!parts.is_empty(), "Slide path is empty: {slide:?}");
        let normalized = parts.join("/");
        output_content.push_str("  ");
        output_content.push_str(&escape_ts_string(&normalized));
        output_content.push_str(",\n");
    }
    output_content.push_str("];\n");
    Ok(output_content)
}

fn run_rust_tests() -> Result<()> {
    println!("Running rust tests...");
    let workspace_root = Path::new(env!("CARGO_WORKSPACE_DIR"));

    let mut cmd = Command::new("mdbook");
    cmd.current_dir(workspace_root).arg("test");
    run_command(&mut cmd)
}

fn resolve_base_ref_env(
    raw: std::result::Result<String, env::VarError>,
) -> Result<String> {
    match raw {
        Ok(value) => resolve_base_ref(Some(&value)),
        Err(env::VarError::NotPresent) => resolve_base_ref(None),
        Err(env::VarError::NotUnicode(raw)) => {
            Err(anyhow!("GITHUB_BASE_REF is not valid UTF-8: {raw:?}"))
        }
    }
}

fn resolve_base_ref(raw: Option<&str>) -> Result<String> {
    let base_ref = match raw {
        Some(s) if !s.is_empty() => s,
        _ => "main",
    };
    ensure!(
        !base_ref.starts_with('-')
            && !base_ref.starts_with('/')
            && !base_ref.starts_with('.')
            && !base_ref.ends_with('/')
            && !base_ref.ends_with('.')
            && !base_ref.contains("..")
            && !base_ref.contains("//")
            && !base_ref.contains("@{")
            && !base_ref.chars().any(|c| {
                c.is_control()
                    || c.is_whitespace()
                    || matches!(c, ':' | '^' | '~' | '?' | '*' | '[' | '\\')
            }),
        "Invalid GITHUB_BASE_REF: {base_ref:?}"
    );
    Ok(base_ref.to_string())
}

fn resolve_cargo_bin_dir(
    cargo_home: std::result::Result<String, env::VarError>,
    home_dir: Option<PathBuf>,
) -> Result<PathBuf> {
    let cargo_home = match cargo_home {
        Ok(raw) => {
            ensure!(
                !raw.is_empty() && !raw.chars().any(|c| c.is_control()),
                "Invalid CARGO_HOME: {raw:?}"
            );
            PathBuf::from(raw)
        }
        Err(env::VarError::NotPresent) => {
            home_dir.ok_or_else(|| anyhow!("No home directory"))?.join(".cargo")
        }
        Err(env::VarError::NotUnicode(raw)) => {
            return Err(anyhow!("CARGO_HOME is not valid UTF-8: {raw:?}"));
        }
    };
    Ok(cargo_home.join("bin"))
}

fn read_html_slide_bounded(
    html_root: &Path,
    slide: &Path,
    max_bytes: u64,
) -> Result<Option<String>> {
    ensure!(
        !slide.as_os_str().is_empty()
            && slide.components().all(|c| matches!(c, Component::Normal(_))),
        "Invalid slide path: {:?}",
        slide
    );
    let canon_root = html_root.canonicalize().with_context(|| {
        format!("Failed to canonicalize {}", html_root.display())
    })?;
    let mut current = canon_root.clone();
    let mut last_meta = None;
    for component in slide.components() {
        current.push(component.as_os_str());
        match fs::symlink_metadata(&current) {
            Ok(meta) => {
                ensure!(
                    !meta.file_type().is_symlink(),
                    "Slide path traverses a symlink: {:?}",
                    slide
                );
                last_meta = Some(meta);
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("Failed to inspect slide: {}", slide.display())
                });
            }
        }
    }
    let meta =
        last_meta.ok_or_else(|| anyhow!("Invalid slide path: {:?}", slide))?;
    if !meta.file_type().is_file() {
        return Ok(None);
    }
    let resolved = current
        .canonicalize()
        .with_context(|| format!("Failed to resolve slide: {}", slide.display()))?;
    ensure!(
        resolved.starts_with(&canon_root),
        "Slide path escapes HTML root: {:?}",
        slide
    );
    ensure!(
        meta.len() <= max_bytes,
        "Slide file {} exceeds maximum size of {} bytes",
        slide.display(),
        max_bytes
    );
    let file = File::open(&resolved)
        .with_context(|| format!("Failed to open slide: {}", slide.display()))?;
    let file_meta = file
        .metadata()
        .with_context(|| format!("Failed to stat slide: {}", slide.display()))?;
    ensure!(
        file_meta.file_type().is_file(),
        "Slide path is not a regular file: {:?}",
        slide
    );
    ensure!(
        file_meta.len() <= max_bytes,
        "Slide file {} exceeds maximum size of {} bytes",
        slide.display(),
        max_bytes
    );
    #[cfg(unix)]
    ensure!(
        (file_meta.dev(), file_meta.ino()) == (meta.dev(), meta.ino()),
        "Slide file changed while opening: {:?}",
        slide
    );
    let rechecked = current.canonicalize().with_context(|| {
        format!("Failed to re-verify slide: {}", slide.display())
    })?;
    ensure!(
        rechecked.starts_with(&canon_root),
        "Slide path escapes HTML root: {:?}",
        slide
    );
    let mut buf = Vec::new();
    file.take(max_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .with_context(|| format!("Failed to read slide: {}", slide.display()))?;
    ensure!(
        (buf.len() as u64) <= max_bytes,
        "Slide file {} exceeds maximum size of {} bytes",
        slide.display(),
        max_bytes
    );
    let content = String::from_utf8(buf).with_context(|| {
        format!("Slide file {} is not valid UTF-8", slide.display())
    })?;
    Ok(Some(content))
}

fn validate_language(language: &str) -> Result<()> {
    let mut chars = language.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    ensure!(valid, "Invalid language code: {language:?}");
    Ok(())
}

fn run_mdbook_command(
    subcommand: &str,
    language: Option<String>,
    output_arg: Option<PathBuf>,
) -> Result<()> {
    let workspace_root = Path::new(env!("CARGO_WORKSPACE_DIR"));

    if let Some(language) = &language {
        validate_language(language)?;
    }

    let mut cmd = Command::new("mdbook");
    cmd.current_dir(workspace_root).arg(subcommand);

    if let Some(language) = &language {
        println!("Language: {language}");
        cmd.env("MDBOOK_BOOK__LANGUAGE", language);
    }

    cmd.arg("-d");
    cmd.arg(get_output_dir(language, output_arg)?);

    run_command(&mut cmd)
}

fn start_web_server(
    language: Option<String>,
    output_arg: Option<PathBuf>,
) -> Result<()> {
    println!("Starting web server ...");
    run_mdbook_command("serve", language, output_arg)
}

fn build(language: Option<String>, output_arg: Option<PathBuf>) -> Result<()> {
    println!("Building course...");
    run_mdbook_command("build", language, output_arg)
}

fn get_output_dir(
    language: Option<String>,
    output_arg: Option<PathBuf>,
) -> Result<PathBuf> {
    // If the 'output' arg is specified by the caller, use that, otherwise output to
    // the 'book/' directory (or the 'book/xx' directory if a language was
    // specified).
    if let Some(d) = output_arg {
        let raw = d.to_string_lossy();
        ensure!(
            !d.as_os_str().is_empty()
                && !raw.starts_with('-')
                && !raw.chars().any(|c| c.is_control()),
            "Invalid output directory: {:?}",
            d
        );
        Ok(d)
    } else if let Some(lang) = language {
        validate_language(&lang)?;
        Ok(Path::new("book").join(lang))
    } else {
        Ok(PathBuf::from("book"))
    }
}

fn resolve_bazel_output_path(
    workspace_dir: &Path,
    raw_output: &str,
) -> Result<PathBuf> {
    let relative_path = raw_output.trim();
    ensure!(
        !relative_path.is_empty()
            && !relative_path.contains('\n')
            && !relative_path.contains('\r')
            && !relative_path.contains('\0'),
        "Unexpected bazel cquery output: {relative_path:?}"
    );
    let rel = Path::new(relative_path);
    ensure!(
        rel.components().all(|c| matches!(c, Component::Normal(_))),
        "Bazel output path must stay relative to workspace: {relative_path:?}"
    );
    Ok(workspace_dir.join(rel))
}

/// Queries Bazel to find the output file path for a given target.
fn get_bazel_output_path(target: &str) -> Result<PathBuf> {
    let workspace_dir = Path::new(env!("CARGO_WORKSPACE_DIR"));
    let output = Command::new("bazel")
        .current_dir(workspace_dir)
        .args(["cquery", "--output=files", "--", target])
        .output()
        .with_context(|| format!("Failed to run bazel cquery for {target}"))?;
    if !output.status.success() {
        return Err(anyhow!(
            "bazel cquery failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let stdout = String::from_utf8(output.stdout)?;
    resolve_bazel_output_path(workspace_dir, &stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_readable_paths_in_slide_list() {
        let slides = vec![
            PathBuf::from("welcome.html"),
            PathBuf::from("android/testing.html"),
            PathBuf::from("everyday-unsafe")
                .join("day1-morning")
                .join("00-welcome.html"),
        ];
        assert_eq!(
            format_slide_list(&slides).unwrap(),
            "export const slides = [\n  \"welcome.html\",\n  \"android/testing.html\",\n  \"everyday-unsafe/day1-morning/00-welcome.html\",\n];\n"
        );
    }

    #[test]
    fn rejects_invalid_slide_list_components() {
        for bad in ["", "../escape.html", "/abs.html", "./cur.html"] {
            assert!(
                format_slide_list(&[PathBuf::from(bad)]).is_err(),
                "expected {bad:?} to be rejected"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_non_utf8_slide_paths() {
        use std::os::unix::ffi::OsStringExt;
        let bad = PathBuf::from(OsString::from_vec(vec![
            b's', b'l', b'i', b'd', b'e', 0xff, b'.', b'h', b't', b'm', b'l',
        ]));
        assert!(format_slide_list(&[bad]).is_err());
    }

    #[test]
    fn escapes_quotes_backslashes_and_injection_payloads() {
        let slides = vec![
            PathBuf::from("evil\"; process.exit(1); //.html"),
            PathBuf::from("dir\\slide.html"),
        ];
        #[cfg(unix)]
        let expected = "export const slides = [\n  \"evil\\\"; process.exit(1); /.html\",\n  \"dir\\\\slide.html\",\n];\n";
        #[cfg(windows)]
        let expected = "export const slides = [\n  \"evil\\\"; process.exit(1); /.html\",\n  \"dir/slide.html\",\n];\n";
        assert_eq!(format_slide_list(&slides).unwrap(), expected);
        assert_eq!(
            escape_ts_string("evil\"; process.exit(1); //.html"),
            "\"evil\\\"; process.exit(1); //.html\""
        );
        assert_eq!(escape_ts_string("dir\\slide.html"), "\"dir\\\\slide.html\"");
    }

    #[test]
    fn escapes_line_terminators_control_chars_and_unicode_units() {
        let slides = vec![PathBuf::from("a\nb\rc\0d\u{2028}e\u{2029}f🦀.html")];
        assert_eq!(
            format_slide_list(&slides).unwrap(),
            "export const slides = [\n  \"a\\u000ab\\u000dc\\u0000d\\u2028e\\u2029f\\ud83e\\udd80.html\",\n];\n"
        );
    }

    #[test]
    fn resolves_and_validates_base_ref() {
        assert_eq!(resolve_base_ref(None).unwrap(), "main");
        assert_eq!(resolve_base_ref(Some("")).unwrap(), "main");
        assert_eq!(resolve_base_ref(Some("release/1.0")).unwrap(), "release/1.0");
        assert_eq!(
            resolve_base_ref_env(Err(env::VarError::NotPresent)).unwrap(),
            "main"
        );
        assert_eq!(
            resolve_base_ref_env(Ok("release/2.0".into())).unwrap(),
            "release/2.0"
        );
        for bad in [
            "--output=evil",
            "-n",
            "main..HEAD",
            "a b",
            "main\n",
            "main@{0}",
            "HEAD:src",
            "main~1",
            "/main",
            ".hidden",
        ] {
            assert!(
                resolve_base_ref(Some(bad)).is_err(),
                "expected {bad:?} to be rejected"
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn rejects_non_utf8_env_vars() {
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(vec![0xff]);
        assert!(
            resolve_base_ref_env(Err(env::VarError::NotUnicode(bad.clone())))
                .is_err()
        );
        assert!(
            resolve_cargo_bin_dir(
                Err(env::VarError::NotUnicode(bad)),
                Some(PathBuf::from("/home/dev")),
            )
            .is_err()
        );
    }

    #[test]
    fn validates_language_output_dir() {
        assert_eq!(get_output_dir(None, None).unwrap(), PathBuf::from("book"));
        assert_eq!(
            get_output_dir(Some("pt-BR".into()), None).unwrap(),
            PathBuf::from("book/pt-BR")
        );
        assert_eq!(
            get_output_dir(None, Some(PathBuf::from("custom/out"))).unwrap(),
            PathBuf::from("custom/out")
        );
        for bad in ["../escape", "/tmp/evil", "-flag", "en/sub", ""] {
            assert!(get_output_dir(Some(bad.into()), None).is_err());
        }
        for bad in ["", "-d", "--flag", "bad\npath"] {
            assert!(
                get_output_dir(None, Some(PathBuf::from(bad))).is_err(),
                "expected output_arg {bad:?} to be rejected"
            );
        }
    }

    #[test]
    fn validates_bazel_output_paths() {
        let ws = Path::new("/workspace");
        assert_eq!(
            resolve_bazel_output_path(ws, "bazel-bin/mdbook-course/mdbook-course\n")
                .unwrap(),
            PathBuf::from("/workspace/bazel-bin/mdbook-course/mdbook-course")
        );
        for bad in
            ["", "/etc/passwd", "../outside", "bazel-bin/a\nbazel-bin/b", "a\0b"]
        {
            assert!(
                resolve_bazel_output_path(ws, bad).is_err(),
                "expected {bad:?} to be rejected"
            );
        }
    }

    #[test]
    fn validates_cargo_home_resolution() {
        assert_eq!(
            resolve_cargo_bin_dir(
                Err(env::VarError::NotPresent),
                Some(PathBuf::from("/home/dev")),
            )
            .unwrap(),
            PathBuf::from("/home/dev/.cargo/bin")
        );
        assert_eq!(
            resolve_cargo_bin_dir(Ok("/custom/cargo".into()), None).unwrap(),
            PathBuf::from("/custom/cargo/bin")
        );
        assert!(resolve_cargo_bin_dir(Ok(String::new()), None).is_err());
        assert!(resolve_cargo_bin_dir(Ok("bad\ncargo".into()), None).is_err());
        assert!(resolve_cargo_bin_dir(Ok("bad\0cargo".into()), None).is_err());
    }

    #[test]
    fn copy_leaves_existing_readonly_dest_intact_when_src_missing() {
        let base = std::env::temp_dir()
            .join(format!("xtask-copy-missing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let dest = base.join("tool");
        fs::write(&dest, b"existing-binary").unwrap();
        let mut perms = fs::metadata(&dest).unwrap().permissions();
        perms.set_readonly(true);
        fs::set_permissions(&dest, perms).unwrap();

        let missing_src = base.join("does-not-exist");
        assert!(copy(&missing_src, &dest).is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"existing-binary");

        #[cfg(not(unix))]
        clear_readonly(&dest);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn copy_overwrites_existing_readonly_dest_and_preserves_permissions() {
        let base = std::env::temp_dir()
            .join(format!("xtask-copy-overwrite-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let src = base.join("new-tool");
        let dest = base.join("tool");
        fs::write(&src, b"new-binary").unwrap();
        fs::write(&dest, b"old-binary").unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&src, fs::Permissions::from_mode(0o555)).unwrap();
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o444)).unwrap();
        }
        #[cfg(not(unix))]
        {
            let mut perms = fs::metadata(&dest).unwrap().permissions();
            perms.set_readonly(true);
            fs::set_permissions(&dest, perms).unwrap();
        }

        let copied = copy(&src, &dest).unwrap();
        assert_eq!(copied, 10);
        assert_eq!(fs::read(&dest).unwrap(), b"new-binary");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&dest).unwrap().permissions().mode() & 0o777,
                0o555
            );
        }

        #[cfg(not(unix))]
        {
            clear_readonly(&dest);
            clear_readonly(&src);
        }
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn copy_creates_missing_parent_bin_dir() {
        let base = std::env::temp_dir()
            .join(format!("xtask-copy-mkdir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        let src = base.join("src-tool");
        fs::write(&src, b"tool-bytes").unwrap();

        let dest = base.join("missing").join("bin").join("tool");
        assert!(!dest.parent().unwrap().exists());
        assert_eq!(copy(&src, &dest).unwrap(), 10);
        assert_eq!(fs::read(&dest).unwrap(), b"tool-bytes");

        fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_and_oversized_html_slides() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir()
            .join(format!("xtask-slides-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let html = base.join("html");
        fs::create_dir_all(&html).unwrap();
        fs::write(html.join("ok.html"), "<html>ok</html>").unwrap();
        fs::write(html.join("big.html"), "x".repeat(128)).unwrap();
        fs::write(base.join("secret.html"), "secret").unwrap();
        symlink(base.join("secret.html"), html.join("link.html")).unwrap();
        let html_canon = html.canonicalize().unwrap();

        assert_eq!(
            read_html_slide_bounded(&html_canon, Path::new("ok.html"), 64)
                .unwrap()
                .as_deref(),
            Some("<html>ok</html>")
        );
        assert!(
            read_html_slide_bounded(&html_canon, Path::new("missing.html"), 64)
                .unwrap()
                .is_none()
        );
        assert!(
            read_html_slide_bounded(&html_canon, Path::new("big.html"), 64).is_err()
        );
        assert!(
            read_html_slide_bounded(&html_canon, Path::new("link.html"), 64)
                .is_err()
        );
        assert!(
            read_html_slide_bounded(&html_canon, Path::new("../secret.html"), 64)
                .is_err()
        );

        fs::remove_dir_all(&base).unwrap();
    }
}
