//! End-to-end tests of the `folio` binary.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use assert_cmd::cargo::CommandCargoExt;
use tempfile::TempDir;

fn folio() -> Command {
    Command::cargo_bin("folio").expect("the folio binary is built")
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn run(command: &mut Command) -> (bool, String, String) {
    let output = command.output().expect("folio runs");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[test]
fn file_builds_next_to_the_working_directory() {
    let dir = TempDir::new().unwrap();
    fs::copy(fixture("basic.md"), dir.path().join("notes.md")).unwrap();

    let (ok, stdout, stderr) = run(folio().current_dir(&dir).arg("notes.md"));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("notes.html"));
    let html = fs::read_to_string(dir.path().join("notes.html")).unwrap();
    assert!(html.contains("<title>Basic Document</title>"));
    assert!(html.contains("data-theme=\"midnight\""));
}

#[test]
fn output_flag_creates_parent_directories() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("public/site/website.html");
    let (ok, _, stderr) = run(folio().arg(fixture("basic.md")).arg("-o").arg(&out));
    assert!(ok, "{stderr}");
    assert!(out.is_file());
}

#[test]
fn theme_flag() {
    let dir = TempDir::new().unwrap();
    let out = dir.path().join("out.html");
    let (ok, _, stderr) =
        run(folio().arg(fixture("basic.md")).args(["--theme", "paper", "-q", "-o"]).arg(&out));
    assert!(ok, "{stderr}");
    assert!(fs::read_to_string(&out).unwrap().contains("data-theme=\"paper\""));
}

#[test]
fn build_subcommand_generates_a_site() {
    let dir = TempDir::new().unwrap();
    copy_dir(&fixture("docs"), &dir.path().join("docs"));

    let (ok, stdout, stderr) = run(folio().current_dir(&dir).args(["build", "./docs"]));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("5 pages"), "{stdout}");
    let html = fs::read_to_string(dir.path().join("docs.html")).unwrap();
    assert!(html.contains("data-mode=\"site\""));
    assert!(html.contains("id=\"/guide/install\""));
}

#[test]
fn config_file_is_discovered_and_overridden_by_flags() {
    let dir = TempDir::new().unwrap();
    let docs = dir.path().join("docs");
    copy_dir(&fixture("docs"), &docs);
    fs::write(
        docs.join("folio.toml"),
        "title = \"Configured\"\ntheme = \"nord\"\noutput = \"../dist/manual.html\"\nsearch = false\nexclude = [\"02-reference\"]\n",
    )
    .unwrap();

    let (ok, stdout, stderr) = run(folio().current_dir(&dir).args(["build", "docs"]));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("4 pages"), "{stdout}");
    let html = fs::read_to_string(dir.path().join("dist/manual.html")).unwrap();
    assert!(html.contains("<title>Configured</title>"));
    assert!(html.contains("data-theme=\"nord\""));
    assert!(!html.contains("id=\"folio-search-index\""));

    let (ok, _, stderr) =
        run(folio().current_dir(&dir).args(["build", "docs", "--theme", "daylight", "-o", "flag.html"]));
    assert!(ok, "{stderr}");
    let html = fs::read_to_string(dir.path().join("flag.html")).unwrap();
    assert!(html.contains("data-theme=\"daylight\""));
}

#[test]
fn explicit_config_and_custom_theme_directory() {
    let dir = TempDir::new().unwrap();
    fs::copy(fixture("basic.md"), dir.path().join("doc.md")).unwrap();
    fs::create_dir(dir.path().join("mytheme")).unwrap();
    fs::write(dir.path().join("mytheme/theme.css"), ":root { --accent: #123456; --bg: #fff; }").unwrap();
    fs::write(dir.path().join("alt.toml"), "theme = \"./mytheme\"\nminify = false\n").unwrap();

    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["doc.md", "--config", "alt.toml"]));
    assert!(ok, "{stderr}");
    let html = fs::read_to_string(dir.path().join("doc.html")).unwrap();
    assert!(html.contains("data-theme=\"mytheme\""));
    assert!(html.contains(":root { --accent: #123456; --bg: #fff; }"));
}

#[test]
fn invalid_config_reports_the_file() {
    let dir = TempDir::new().unwrap();
    fs::copy(fixture("basic.md"), dir.path().join("doc.md")).unwrap();
    fs::write(dir.path().join("folio.toml"), "theem = \"paper\"\n").unwrap();

    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("doc.md"));
    assert!(!ok);
    assert!(stderr.contains("folio.toml") && stderr.contains("theem"), "{stderr}");
}

#[test]
fn errors_exit_non_zero() {
    let dir = TempDir::new().unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("missing.md"));
    assert!(!ok);
    assert!(stderr.contains("input not found"));

    let (ok, _, stderr) = run(folio().current_dir(&dir));
    assert!(!ok);
    assert!(stderr.contains("no input given"));

    fs::create_dir(dir.path().join("empty")).unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["build", "empty"]));
    assert!(!ok);
    assert!(stderr.contains("no Markdown files"));

    let (ok, _, stderr) = run(folio().arg(fixture("basic.md")).args(["--theme", "nope", "-o"]).arg(dir.path().join("x.html")));
    assert!(!ok);
    assert!(stderr.contains("unknown theme"));
}

#[test]
fn themes_subcommand_lists_builtin_themes() {
    let (ok, stdout, _) = run(folio().arg("themes"));
    assert!(ok);
    for theme in ["midnight", "daylight", "paper", "nord"] {
        assert!(stdout.contains(theme));
    }
}

#[test]
fn watch_mode_rebuilds_on_change() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("live.md");
    let output = dir.path().join("live.html");
    fs::write(&source, "# Before\n").unwrap();

    let mut child = folio()
        .current_dir(&dir)
        .args(["live.md", "--watch"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let wait_for = |needle: &str| {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if fs::read_to_string(&output).is_ok_and(|html| html.contains(needle)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        false
    };

    let built = wait_for("<title>Before</title>");
    // Give the watcher a moment to start listening before changing the file.
    std::thread::sleep(Duration::from_millis(500));
    fs::write(&source, "# After\n").unwrap();
    let rebuilt = wait_for("<title>After</title>");

    child.kill().unwrap();
    child.wait().unwrap();
    assert!(built, "initial build did not happen");
    assert!(rebuilt, "the change was not picked up");
}

#[test]
fn malformed_markdown_builds_with_warnings() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("doc.md"),
        "---\ntitle: Doc\norder: soon\n---\n# Doc\n\n![logo](missing.png)\n\n```rust\nfn main() {}\n",
    )
    .unwrap();
    let (ok, stdout, stderr) = run(folio().current_dir(&dir).arg("doc.md"));
    assert!(ok, "{stderr}");
    assert!(stdout.contains("3 warnings"), "{stdout}");
    // Lines are counted from the top of the file, front matter included.
    assert!(stderr.contains("doc.md:3: `order` must be a whole number"), "{stderr}");
    assert!(stderr.contains("doc.md:7: image `missing.png` not found"), "{stderr}");
    assert!(stderr.contains("doc.md:9: code block opened with ``` is never closed"), "{stderr}");

    // `--quiet` hides the status line but not the warnings.
    let (ok, stdout, stderr) = run(folio().current_dir(&dir).args(["doc.md", "-q"]));
    assert!(ok && stdout.is_empty());
    assert!(stderr.contains("warning:"), "{stderr}");
}

#[test]
fn broken_links_between_pages_are_reported() {
    let dir = TempDir::new().unwrap();
    let docs = dir.path().join("docs");
    fs::create_dir(&docs).unwrap();
    fs::write(docs.join("index.md"), "# Home\n\n[ok](guide.md) [gone](missing.md) [site](https://x.dev/a.md)\n").unwrap();
    fs::write(docs.join("guide.md"), "# Guide\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["build", "docs"]));
    assert!(ok, "{stderr}");
    assert!(stderr.contains("index.md:3: broken link: `missing.md`"), "{stderr}");
    assert_eq!(stderr.matches("warning:").count(), 1, "{stderr}");
}

#[test]
fn broken_links_in_a_site_explain_the_cause() {
    let dir = TempDir::new().unwrap();
    let docs = dir.path().join("docs");
    fs::create_dir_all(docs.join("01-guide")).unwrap();
    fs::create_dir_all(docs.join("files")).unwrap();
    fs::write(docs.join("files/notes.txt"), "notes").unwrap();
    fs::write(docs.join("01-guide/01-install.md"), "# Install\n\n## Requirements\n").unwrap();
    fs::write(docs.join("draft.md"), "---\ndraft: true\n---\n# Draft\n").unwrap();
    fs::write(
        docs.join("index.md"),
        "# Home\n\n\
         [ok](01-guide/01-install.md#requirements) [file](files/notes.txt)\n\
         [anchor](01-guide/01-install.md#requirement)\n\
         [moved](guide/install.md)\n\
         [draft](draft.md)\n\
         [outside](../README.md)\n\
         [pdf](files/report.pdf)\n\
         ![folder](files)\n",
    )
    .unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["build", "docs"]));
    assert!(ok, "{stderr}");
    let expected = [
        "index.md:4: broken link: `01-guide/01-install.md#requirement` — the page has no heading `#requirement` — did you mean `#requirements`?",
        "index.md:5: broken link: `guide/install.md` not found — did you mean `01-guide/01-install.md`?",
        "index.md:6: broken link: `draft.md` is a draft or excluded from the site, so it is not a page",
        "index.md:7: broken link: `../README.md` points outside the documentation directory",
        "index.md:8: broken link: `files/report.pdf` not found at ",
        "index.md:9: image `files` is a directory (",
    ];
    for line in expected {
        assert!(stderr.contains(line), "missing {line:?} in:\n{stderr}");
    }
    assert_eq!(stderr.matches("warning:").count(), expected.len(), "{stderr}");
}

#[test]
fn single_file_links_and_images_are_checked() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("other.md"), "# Other\n").unwrap();
    fs::write(dir.path().join("My Logo.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\"/>").unwrap();
    fs::write(
        dir.path().join("doc.md"),
        "# Doc\n\n[ok](other.md) [gone](missing.md) ![logo](My%20Logo.svg) ![gone](img/none.png)\n",
    )
    .unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("doc.md"));
    assert!(ok, "{stderr}");
    assert!(stderr.contains("doc.md:3: broken link: `missing.md` not found"), "{stderr}");
    assert!(stderr.contains("doc.md:3: image `img/none.png` not found"), "{stderr}");
    assert_eq!(stderr.matches("warning:").count(), 2, "{stderr}");
    let html = fs::read_to_string(dir.path().join("doc.html")).unwrap();
    assert!(html.contains("data:image/svg+xml;base64,"), "encoded image path is embedded");
}

#[test]
fn invalid_paths_are_explained() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("README.md"), "# Readme\n").unwrap();

    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("READNE.md"));
    assert!(!ok);
    assert!(stderr.contains("input not found: READNE.md — did you mean README.md?"), "{stderr}");

    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("nodir/README.md"));
    assert!(!ok);
    assert!(stderr.contains("input not found: nodir/README.md — directory nodir does not exist"), "{stderr}");

    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["README.md", "-o", "README.md/out.html"]));
    assert!(!ok);
    assert!(
        stderr.contains("cannot write output README.md/out.html: README.md is a file, not a directory"),
        "{stderr}"
    );
}

#[test]
fn non_utf8_input_is_explained() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("latin1.md"), b"# Caf\xe9\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("latin1.md"));
    assert!(!ok);
    assert!(stderr.contains("latin1.md: not valid UTF-8 (invalid byte at offset 5)"), "{stderr}");
}

#[test]
fn strict_mode_fails_on_warnings_without_writing_output() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("doc.md"), "# Doc\n\n```rust\nfn main() {}\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["doc.md", "--strict"]));
    assert!(!ok);
    assert!(stderr.contains("build failed in strict mode: 1 warning — no output written"), "{stderr}");
    assert!(stderr.contains("doc.md:3: code block opened with ``` is never closed"), "{stderr}");
    assert!(!dir.path().join("doc.html").exists());

    fs::write(dir.path().join("clean.md"), "# Clean\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["clean.md", "--strict"]));
    assert!(ok, "{stderr}");
    assert!(dir.path().join("clean.html").exists());
}

#[test]
fn output_that_would_destroy_input_is_refused() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.md"), "# A\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["a.md", "-o", "a.md"]));
    assert!(!ok);
    assert!(stderr.contains("output a.md is an input Markdown file"), "{stderr}");
    assert_eq!(fs::read_to_string(dir.path().join("a.md")).unwrap(), "# A\n");

    fs::create_dir(dir.path().join("site")).unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["a.md", "-o", "site"]));
    assert!(!ok);
    assert!(stderr.contains("output site is a directory — pass a file path such as site/index.html"), "{stderr}");
}

#[test]
fn cli_errors_suggest_a_fix() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("a.md"), "# A\n").unwrap();

    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["a.md", "--theme", "midnite"]));
    assert!(!ok);
    assert!(stderr.contains("did you mean `midnight`?"), "{stderr}");

    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["a.md", "-c", "nope.toml"]));
    assert!(!ok);
    assert!(stderr.contains("config file not found: nope.toml"), "{stderr}");

    fs::write(dir.path().join("folio.toml"), "toc_depth = 9\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).arg("a.md"));
    assert!(!ok);
    assert!(stderr.contains("`toc_depth` must be between 1 and 6, got 9"), "{stderr}");
}

#[test]
fn site_of_only_drafts_says_so() {
    let dir = TempDir::new().unwrap();
    let docs = dir.path().join("docs");
    fs::create_dir(&docs).unwrap();
    fs::write(docs.join("a.md"), "---\ndraft: true\n---\n# A\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["build", "docs"]));
    assert!(!ok);
    assert!(stderr.contains("its only Markdown file is a draft"), "{stderr}");
}

#[test]
fn safe_mode_neutralizes_untrusted_markdown() {
    let dir = TempDir::new().unwrap();
    let docs = dir.path().join("docs");
    fs::create_dir(&docs).unwrap();
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
    fs::write(dir.path().join("secret.svg"), svg).unwrap();
    fs::write(docs.join("inside.svg"), svg).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("secret.svg"), docs.join("linked.svg")).unwrap();
    fs::write(
        docs.join("doc.md"),
        "# Doc\n\n\
         <script>alert(1)</script>\n\n\
         Press <kbd>Ctrl</kbd> or <b onclick=\"steal()\">click</b> [me](javascript:alert(2)) [ok](https://x.dev)\n\n\
         ![in](inside.svg) ![out](../secret.svg) ![link](linked.svg)\n\n\
         ```rust\nfn main() {}\n```\n",
    )
    .unwrap();

    // Default: the author is trusted and everything passes through.
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["docs/doc.md", "-o", "trusted.html"]));
    assert!(ok, "{stderr}");
    let trusted = fs::read_to_string(dir.path().join("trusted.html")).unwrap();
    assert!(trusted.contains("<script>alert(1)</script>"));
    assert!(trusted.contains("onclick=\"steal()\""));
    assert!(trusted.contains("href=\"javascript:alert(2)\""));

    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["docs/doc.md", "-o", "safe.html", "--safe"]));
    assert!(ok, "{stderr}");
    let safe = fs::read_to_string(dir.path().join("safe.html")).unwrap();
    // The search index holds the text as JSON (with `</` escaped), which is inert.
    assert!(!safe.contains("<script>alert(1)</script>"), "script survived");
    assert!(!safe.contains("onclick=\"steal()\""), "event handler survived");
    assert!(safe.contains("&lt;b onclick=&quot;steal()&quot;&gt;"), "blocked markup is shown as text");
    assert!(!safe.contains("javascript:alert"), "javascript: link survived");
    assert!(safe.contains("<kbd>Ctrl</kbd>"), "plain tags are kept");
    assert!(safe.contains("href=\"https://x.dev\""));
    assert!(safe.contains("class=\"anchor\""), "Folio's own markup is unaffected");
    assert!(safe.contains("class=\"code-block\""));
    assert_eq!(safe.matches("data:image/svg+xml;base64,").count(), 1, "only the image inside docs/ is embedded");

    assert!(stderr.contains("doc.md:3: raw HTML `<script>` is not allowed in safe mode"), "{stderr}");
    assert!(stderr.contains("doc.md:5: raw HTML `<b onclick=\"steal()\">`"), "{stderr}");
    assert!(stderr.contains("doc.md:5: link target `javascript:alert(2)` uses a scheme that is not allowed"), "{stderr}");
    assert!(stderr.contains("image `../secret.svg` resolves outside the documentation directory"), "{stderr}");
    #[cfg(unix)]
    assert!(stderr.contains("image `linked.svg` resolves outside the documentation directory"), "{stderr}");

    // `safe = true` in folio.toml does the same.
    fs::write(docs.join("folio.toml"), "safe = true\n").unwrap();
    let (ok, _, stderr) = run(folio().current_dir(&dir).args(["docs/doc.md", "-o", "config.html"]));
    assert!(ok, "{stderr}");
    assert!(!fs::read_to_string(dir.path().join("config.html")).unwrap().contains("<script>alert(1)</script>"));
}
