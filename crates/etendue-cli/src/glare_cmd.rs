//! `etendue glare <scene> <scenario>`: the mirror-footprint glare criterion at every capture —
//! where each camera sees the scene's light table mirrored in the target's cover, whether an edge
//! of the light crosses the pattern, and the contrast the veil leaves (P27). Geometric and
//! closed-form: milliseconds per view, no render.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use clap::Args;
use etendue_cli::{bake_file, load};
use etendue_core::radiometry::mirror::{Criteria, Options};
use etendue_kinematics::BakeOptions;
use etendue_synth::glare::{
    ENCLOSURE_NOTE, GlareReport, NOTE, Summary, TierShares, scenario, summarise,
};

/// `etendue glare`'s arguments.
#[derive(Args)]
pub struct GlareArgs {
    /// Scene file.
    scene: PathBuf,
    /// Scenario file.
    scenario: PathBuf,
    /// Write the report (JSON: every view, the summary).
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Keep each view's footprint and overlap polygons (world points) in the report.
    #[arg(long)]
    polygons: bool,
    /// Only the captures whose target is this far above the light's plane, metres (`MIN MAX`).
    #[arg(long, num_args = 2, value_names = ["MIN", "MAX"])]
    height: Option<Vec<f64>>,
    /// Tier 2: the veil's largest change across one feature pitch, relative to the veiled white.
    #[arg(long, default_value_t = Criteria::default().max_gradient)]
    max_gradient: f64,
    /// Tier 3: the lowest contrast `(L_w + L_m)/(L_b + L_m)` allowed in view.
    #[arg(long, default_value_t = Criteria::default().min_contrast)]
    min_contrast: f64,
    /// Columns of the image grid the veil is sampled on.
    #[arg(long, default_value_t = Options::default().grid_cols)]
    grid_cols: u32,
}

fn pct(x: f64) -> String {
    format!("{:5.1} %", 100.0 * x)
}

fn tiers(t: &TierShares) -> String {
    format!(
        "{}  {}  {}",
        pct(t.dark_field),
        pct(t.edge_free),
        pct(t.contrast)
    )
}

fn opt(x: Option<f64>, digits: usize) -> String {
    x.map_or_else(|| "–".to_owned(), |v| format!("{v:.digits$}"))
}

/// The summary as printed.
fn print_summary(s: &Summary, criteria: &Criteria) {
    println!(
        "{} view(s) seeing a pattern; tiers: dark field · edge-free (gradient ≤ {}) · contrast ≥ {}",
        s.views, criteria.max_gradient, criteria.min_contrast
    );
    println!(
        "{:<14} {:>5}  {:>7}  {:>7}  {:>7}  {:>8}  {:>9}",
        "camera", "views", "dark", "no edge", "contr.", "c min", "r_in ≥ m"
    );
    for (id, c) in &s.cameras {
        println!(
            "{id:<14} {:>5}  {}  {:>8}  {:>9}",
            c.views,
            tiers(&c.pass),
            opt(c.contrast_min, 2),
            opt(c.dark_field_inner_radius_m, 3)
        );
    }
    println!(
        "{:<14} {:>5}  {}   median of the views' minimum contrast {}",
        "all",
        s.views,
        tiers(&s.pass),
        opt(s.contrast_min_median, 2)
    );
    if let Some(w) = &s.worst {
        println!(
            "worst: {} at capture {} (sample {}): contrast {:.2}, {} of its footprint on the light",
            w.camera,
            w.capture,
            w.sample,
            w.contrast_min,
            pct(w.overlap_fraction).trim()
        );
    }
}

/// Run `etendue glare`.
pub fn run(args: &GlareArgs) -> Result<()> {
    let loaded = load(&args.scene)?;
    let baked = bake_file(&loaded, &args.scenario, BakeOptions::default())?;
    let models = loaded
        .scene
        .cameras
        .iter()
        .map(|c| c.params.build())
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("camera model: {e}"))?;
    let options = Options {
        grid_cols: args.grid_cols,
        criteria: Criteria {
            max_gradient: args.max_gradient,
            min_contrast: args.min_contrast,
        },
        ..Options::default()
    };
    let started = std::time::Instant::now();
    let mut report: GlareReport =
        scenario(&loaded.scene, &models, &baked, &options, args.polygons)?;
    let elapsed = started.elapsed();
    if let Some([lo, hi]) = args.height.as_deref().map(|h| [h[0], h[1]]) {
        report
            .rows
            .retain(|r| (lo..=hi).contains(&r.target_height_m));
        report.summary = summarise(&report.rows);
        println!("targets {:.0}–{:.0} mm above the light", 1e3 * lo, 1e3 * hi);
    }
    if report.rows.is_empty() {
        println!("no capture sees a planar target under an annulus or area light");
    } else {
        print_summary(&report.summary, &report.criteria);
    }
    println!(
        "{NOTE} ({} views in {:.0} ms)",
        report.rows.len(),
        elapsed.as_secs_f64() * 1e3
    );
    if !loaded.scene.enclosures.is_empty() {
        println!("warning: {ENCLOSURE_NOTE}");
    }
    if let Some(out) = &args.output {
        write(out, &report)?;
        println!("report → {}", out.display());
    }
    Ok(())
}

fn write(path: &Path, report: &GlareReport) -> Result<()> {
    let text = serde_json::to_string_pretty(report)?;
    std::fs::write(path, text + "\n").with_context(|| format!("writing {}", path.display()))
}
