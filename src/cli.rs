//! Command-line interface.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use clap::{Args, Parser, Subcommand};
use notify::{EventKind, RecursiveMode, Watcher};

use crate::config::{Overrides, Settings};
use crate::error::{Error, Result};

#[derive(Debug, Parser)]
#[command(
    name = "folio",
    version,
    about = "Fast Markdown publishing, beautifully rendered.",
    args_conflicts_with_subcommands = true
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    #[command(flatten)]
    pub args: BuildArgs,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Build a Markdown file or a documentation directory into a single HTML file
    Build(BuildArgs),
    /// List the built-in themes
    Themes,
}

#[derive(Debug, Args)]
pub struct BuildArgs {
    /// Markdown file or directory of Markdown files
    pub input: Option<PathBuf>,

    /// Output HTML file [default: <input name>.html]
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,

    /// Theme name or path to a theme directory [default: midnight]
    #[arg(short, long, value_name = "THEME")]
    pub theme: Option<String>,

    /// Path to a config file [default: folio.toml beside the input]
    #[arg(short, long, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Override the site title
    #[arg(long, value_name = "TITLE")]
    pub title: Option<String>,

    /// Rebuild whenever the sources change
    #[arg(short, long)]
    pub watch: bool,

    /// Do not minify embedded CSS and JavaScript
    #[arg(long)]
    pub no_minify: bool,

    /// Do not embed the search index
    #[arg(long)]
    pub no_search: bool,

    /// Treat every warning as an error: fail the build and write no output
    #[arg(long)]
    pub strict: bool,

    /// Treat Markdown authors as untrusted: keep only plain HTML tags, drop
    /// unsafe link schemes and embed images only from inside the input directory
    #[arg(long)]
    pub safe: bool,

    /// Suppress status output
    #[arg(short, long)]
    pub quiet: bool,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Some(Command::Themes) => {
            for theme in crate::theme::assets::BUILTIN {
                println!("{:<10} {}", theme.name, theme.description);
            }
            Ok(())
        }
        Some(Command::Build(args)) => run_build(args),
        None => run_build(cli.args),
    }
}

fn run_build(args: BuildArgs) -> Result<()> {
    let input = args.input.clone().ok_or(Error::MissingInput)?;
    let load = || {
        Settings::load(
            &input,
            args.config.as_deref(),
            Overrides {
                title: args.title.clone(),
                theme: args.theme.clone(),
                output: args.output.clone(),
                no_minify: args.no_minify,
                no_search: args.no_search,
                strict: args.strict,
                safe: args.safe,
            },
        )
    };

    let settings = load()?;
    let report = build_and_report(&input, &settings, args.quiet)?;
    if args.watch {
        watch(&input, settings, &report.output, &load, args.quiet)?;
    }
    Ok(())
}

fn build_and_report(input: &Path, settings: &Settings, quiet: bool) -> Result<crate::BuildReport> {
    let report = crate::build(input, settings)?;
    // Warnings are not status output: `--quiet` keeps them so problems are never hidden.
    for diagnostic in &report.warnings {
        eprintln!("\x1b[33mwarning:\x1b[0m {diagnostic}");
    }
    if !quiet {
        let pages = if report.pages == 1 { "1 page".to_string() } else { format!("{} pages", report.pages) };
        let warnings = match report.warnings.len() {
            0 => String::new(),
            1 => " · 1 warning".to_string(),
            n => format!(" · {n} warnings"),
        };
        println!(
            "\x1b[32m✓\x1b[0m {} → \x1b[1m{}\x1b[0m  \x1b[2m{pages} · {} · {:.1?}{warnings}\x1b[0m",
            input.display(),
            report.output.display(),
            human_size(report.bytes),
            report.elapsed,
        );
    }
    Ok(report)
}

fn human_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Rebuild on every change to the input, the config file or a custom theme.
fn watch(
    input: &Path,
    mut settings: Settings,
    output: &Path,
    reload: &dyn Fn() -> Result<Settings>,
    quiet: bool,
) -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |event| {
        let _ = tx.send(event);
    })?;

    // Watching a file's directory survives editors that save by replacing the file.
    let input_abs = input.canonicalize().map_err(|e| Error::io(input, e))?;
    let input_is_dir = input_abs.is_dir();
    let input_root = if input_is_dir {
        input_abs.clone()
    } else {
        input_abs.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."))
    };
    let mode = if input_is_dir { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
    watcher.watch(&input_root, mode)?;

    let config_abs = settings.config_path.as_ref().and_then(|p| p.canonicalize().ok());
    if let Some(dir) = config_abs.as_deref().and_then(Path::parent) {
        if !dir.starts_with(&input_root) || !input_is_dir {
            let _ = watcher.watch(dir, RecursiveMode::NonRecursive);
        }
    }
    let theme_dir = Path::new(&settings.theme).canonicalize().ok().filter(|p| p.is_dir());
    if let Some(dir) = &theme_dir {
        let _ = watcher.watch(dir, RecursiveMode::Recursive);
    }

    let output_abs = output.canonicalize().unwrap_or_else(|_| output.to_path_buf());
    let relevant = |path: &Path| {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path == output_abs || name.starts_with('.') || name.ends_with('~') || name.ends_with(".tmp") {
            return false;
        }
        if Some(path) == config_abs.as_deref() || theme_dir.as_deref().is_some_and(|d| path.starts_with(d)) {
            return true;
        }
        // For a single file, only that file and the assets beside it matter.
        input_is_dir || path == input_abs || !crate::input::discovery::is_markdown(path)
    };

    if !quiet {
        println!("\x1b[2mWatching {} — press Ctrl+C to stop\x1b[0m", input.display());
    }
    loop {
        let Ok(event) = rx.recv() else { return Ok(()) };
        let mut dirty = is_change(&event, &relevant);
        // Debounce: editors emit bursts of events for a single save.
        while let Ok(next) = rx.recv_timeout(Duration::from_millis(120)) {
            dirty |= is_change(&next, &relevant);
        }
        if !dirty {
            continue;
        }
        let result = reload().and_then(|fresh| {
            settings = fresh;
            build_and_report(input, &settings, quiet)
        });
        if let Err(err) = result {
            eprintln!("\x1b[31merror:\x1b[0m {err}");
        }
    }
}

fn is_change(event: &notify::Result<notify::Event>, relevant: &dyn Fn(&Path) -> bool) -> bool {
    match event {
        Ok(event) => {
            !matches!(event.kind, EventKind::Access(_)) && event.paths.iter().any(|p| relevant(p))
        }
        Err(_) => false,
    }
}
