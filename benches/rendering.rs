//! Rendering benchmarks. Run with `cargo bench`.

use std::fs;
use std::hint::black_box;
use std::path::Path;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use folio::markdown::{self, RenderContext};
use folio::Settings;

const BASIC: &str = include_str!("../tests/fixtures/basic.md");
const COMPLEX: &str = include_str!("../tests/fixtures/complex.md");

/// A long document: the complex fixture repeated with unique headings.
fn long_document(sections: usize) -> String {
    let body = COMPLEX.split_once("# Kitchen Sink").map(|(_, rest)| rest).unwrap_or(COMPLEX);
    let body = body.replace("[^note]: The footnote text.", "").replace("[^note]", "");
    let mut doc = String::from("# Long Document\n");
    for i in 0..sections {
        doc.push_str(&format!("\n## Part {i}\n"));
        doc.push_str(&body.replace("\n## ", "\n### ").replace("\n### ", &format!("\n### {i}: ")));
    }
    doc
}

/// Markdown → HTML fragment (parse, highlight, anchors, search sections).
fn bench_markdown(c: &mut Criterion) {
    markdown::code::warm_up();
    let long = long_document(40);
    let mut group = c.benchmark_group("markdown");
    for (name, source) in [("basic", BASIC), ("complex", COMPLEX), ("long", long.as_str())] {
        group.throughput(Throughput::Bytes(source.len() as u64));
        group.bench_with_input(BenchmarkId::from_parameter(name), source, |b, source| {
            b.iter(|| markdown::render(black_box(source), &RenderContext::standalone()))
        });
    }
    group.finish();
}

/// Markdown → complete self-contained HTML document.
fn bench_document(c: &mut Criterion) {
    let mut group = c.benchmark_group("document");
    let minified = Settings::default();
    let plain = Settings { minify: false, ..Settings::default() };
    group.bench_function("complex/minified", |b| {
        b.iter(|| folio::render_markdown(black_box(COMPLEX), &minified).unwrap())
    });
    group.bench_function("complex/unminified", |b| {
        b.iter(|| folio::render_markdown(black_box(COMPLEX), &plain).unwrap())
    });
    group.finish();
}

/// A documentation directory, read from disk and rendered in parallel.
fn bench_site(c: &mut Criterion) {
    let fixture = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/docs"));
    let settings = Settings::default();

    let dir = tempfile::tempdir().unwrap();
    let page = long_document(4);
    for section in 0..10 {
        let section_dir = dir.path().join(format!("{section:02}-section"));
        fs::create_dir_all(&section_dir).unwrap();
        for n in 0..20 {
            fs::write(section_dir.join(format!("{n:02}-page.md")), &page).unwrap();
        }
    }

    let mut group = c.benchmark_group("site");
    group.sample_size(20);
    group.bench_function("fixture (5 pages)", |b| {
        b.iter(|| folio::generate(black_box(fixture), &settings).unwrap())
    });
    group.bench_function("generated (200 pages)", |b| {
        b.iter(|| folio::generate(black_box(dir.path()), &settings).unwrap())
    });
    group.finish();
}

criterion_group!(benches, bench_markdown, bench_document, bench_site);
criterion_main!(benches);
