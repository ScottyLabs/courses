//! Inspect scrape data or build the SQLite catalogs.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, ensure};
use clap::Parser;
use tracing::info;
use tracing_subscriber::EnvFilter;

use courses_index::{catalog, load};

#[derive(Parser, Debug)]
#[command(about = "Build the course catalog artifact")]
struct Args {
    /// Path to the scrape output root. The directory should contain one subdirectory per student (named by AndrewID), each with `courses_history/`, `programs/`, and `syllabi/` underneath. The loader walks every immediate subdirectory and consolidates.
    #[arg(long, env = "EXPORTED_ROOT", default_value = "exported")]
    exported_root: PathBuf,

    /// Explicit local FCE CSV override. SQLite builds otherwise fetch the encrypted CDN source.
    #[arg(long, env = "FCE_CSV")]
    fce_csv: Option<PathBuf>,

    /// Print a single course by code after loading (e.g. `--pick 15-122`).
    #[arg(long)]
    pick: Option<String>,

    /// Print one professor whose name contains this substring (case-insensitive).
    #[arg(long)]
    prof: Option<String>,

    /// Build SQLite catalogs from this Stellic scraper output directory.
    #[arg(long)]
    import_catalog: Option<PathBuf>,

    /// Directory for generated SQLite catalogs.
    #[arg(long, visible_alias = "write-catalog")]
    output: Option<PathBuf>,

    /// Verify and publish the generated public/member catalogs to S3 (requires publisher credentials).
    #[arg(long, conflicts_with_all = ["pick", "prof"])]
    publish: bool,
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let args = Args::parse();

    if args.import_catalog.is_some() || args.output.is_some() || args.publish {
        let output = args.output.as_deref().unwrap_or(Path::new("data/catalog"));
        let downloaded = if args.fce_csv.is_none() {
            Some(courses_index::fce_source::fetch()?)
        } else {
            None
        };
        let fce_csv = args
            .fce_csv
            .as_deref()
            .or_else(|| downloaded.as_ref().map(|file| file.path()))
            .context("FCE source is required")?;
        catalog::build_with_fces(
            args.import_catalog
                .as_deref()
                .unwrap_or(&args.exported_root),
            output,
            Some(fce_csv),
        )?;
        if args.publish {
            let python =
                std::env::var_os("CATALOG_PUBLISH_PYTHON").unwrap_or_else(|| "python3".into());
            publish_catalog(&python, output)?;
        }
        return Ok(());
    }

    let corpus = load::run(
        &args.exported_root,
        args.fce_csv
            .as_deref()
            .unwrap_or(Path::new("data/fces.csv")),
    )?;
    info!(
        courses = corpus.courses.len(),
        professors = corpus.professors.len(),
        sections = corpus.sections.len(),
        fce_rows = corpus.fce_rows.len(),
        "load complete"
    );

    if let Some(code) = args.pick {
        match corpus.courses.iter().find(|c| c.code == code) {
            Some(c) => {
                let n_sections = corpus
                    .sections
                    .iter()
                    .filter(|s| s.course_id == c.id)
                    .count();
                println!("{:#?}", c);
                println!("section_rows_for_course = {n_sections}");
            }
            None => eprintln!("no course with code {code}"),
        }
    }

    if let Some(needle) = args.prof {
        let lower = needle.to_lowercase();
        match corpus
            .professors
            .iter()
            .find(|p| p.name.to_lowercase().contains(&lower))
        {
            Some(p) => {
                let n_fce = corpus
                    .fce_rows
                    .iter()
                    .filter(|r| r.instructor_id == Some(p.id))
                    .count();
                println!("{:#?}", p);
                println!("fce_rows_for_prof = {n_fce}");
            }
            None => eprintln!("no professor matching {needle}"),
        }
    }

    let mut top: Vec<(&str, &str, f32)> = corpus
        .courses
        .iter()
        .map(|c| (c.code.as_str(), c.name.as_str(), c.pagerank))
        .collect();
    top.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    println!("\nTop 15 courses by PageRank:");
    for (code, name, score) in top.iter().take(15) {
        println!("  {score:.6}  {code:8}  {name}");
    }

    Ok(())
}

fn publish_catalog(python: &std::ffi::OsStr, root: &Path) -> Result<()> {
    let status = Command::new(python)
        .arg("scripts/publish_catalog.py")
        .arg("--root")
        .arg(root)
        .status()
        .context("running publisher; run from the repository root with Python available")?;
    ensure!(
        status.success(),
        "Catalog verification or publication failed ({status})"
    );
    Ok(())
}
