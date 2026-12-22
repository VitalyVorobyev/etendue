//! `etendue light score <scene> <scenario> --photometric <document>`: how many of a ring grid's
//! markers the cell's light is expected to let the detector find, without a render; and
//! `etendue light suggest`: other lights for the same cell that let it find more.

use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use etendue_cli::{bake_file, light, load, render::photometric};
use etendue_kinematics::BakeOptions;
use etendue_light::solve::FINE;
use etendue_light::view::Options;
use etendue_light::{Request, Score};
use etendue_scene::{LightShape, LightSpec};

/// The cell to predict.
#[derive(Args)]
pub struct Cell {
    /// Scene file.
    scene: PathBuf,
    /// Scenario file.
    scenario: PathBuf,
    /// The photometric document: the sensor, the exposure and the lens blur.
    #[arg(long)]
    photometric: PathBuf,
}

/// `etendue light`'s commands.
#[derive(Subcommand)]
pub enum LightCommand {
    /// Predict what share of a coded ring grid's markers the detector finds, at every capture.
    Score {
        #[command(flatten)]
        cell: Cell,
        /// Write the score (JSON) here.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Write every view with every marker (JSON) here.
        #[arg(long)]
        markers: Option<PathBuf>,
    },
    /// Search for lights that let the detector find more markers, in the same cell.
    Suggest {
        #[command(flatten)]
        cell: Cell,
        /// The most lights.
        #[arg(long, default_value_t = Request::default().max_lights)]
        max_lights: usize,
        /// The lights' radiant power together, W (default: the present lights', at least 21).
        #[arg(long)]
        max_power: Option<f64>,
        /// Keep every light this far from the rig's axis, metres.
        #[arg(long, default_value_t = Request::default().clear_radius_m)]
        clear_radius: f64,
        /// Light set-ups sampled before the best are refined.
        #[arg(long, default_value_t = Request::default().samples)]
        samples: usize,
        /// The seed; the same one gives the same suggestions.
        #[arg(long, default_value_t = Request::default().seed)]
        seed: u64,
        /// Write the suggestions (JSON) here.
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

fn station(cell: &Cell) -> Result<etendue_light::Station> {
    let loaded = load(&cell.scene)?;
    let baked = bake_file(&loaded, &cell.scenario, BakeOptions::default())?;
    light::station(&loaded, &baked, &photometric::read(&cell.photometric)?)
}

fn print(s: &Score) {
    println!(
        "expected found: {:.1} % ({:.0} of {} markers wholly in view, {} view(s), {} losing over a fifth)",
        100.0 * s.share,
        s.found,
        s.whole,
        s.views,
        s.views_lost
    );
    println!(
        "centre noise {:.4} px; white {:.0}, black {:.0}, veil {:.1} DN; contrast {:.2}; blur {:.2} px; saturated {:.1} %",
        s.noise_px,
        s.white_dn,
        s.black_dn,
        s.veil_dn,
        s.contrast,
        s.blur_px,
        100.0 * s.saturated
    );
    println!(
        "light {:.1} W; mirrored in {} view(s), with a harmful edge in {}",
        s.radiant_power_w, s.mirrored_views, s.veil_step_views
    );
    for n in &s.notes {
        println!("note: {n}");
    }
    for n in &s.outside_validated {
        println!("not checked against renders: {n}");
    }
}

fn write(path: &Path, text: String) -> Result<()> {
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

fn run_score(cell: &Cell, output: Option<&Path>, markers: Option<&Path>) -> Result<()> {
    let station = station(cell)?;
    let start = Instant::now();
    let options = Options {
        markers: markers.is_some(),
        ..Options::default()
    };
    let views = etendue_light::predict(&station, FINE, &options)?;
    let score = etendue_light::score::aggregate(&station, &views);
    print(&score);
    println!("in {:.2} s", start.elapsed().as_secs_f64());
    if let Some(path) = output {
        write(path, serde_json::to_string_pretty(&score)?)?;
    }
    if let Some(path) = markers {
        write(path, serde_json::to_string(&views)?)?;
    }
    Ok(())
}

fn light(l: &LightSpec) -> String {
    let at = l.parent_se3_self.translation.vector;
    let shape = match &l.shape {
        LightShape::Annulus {
            inner_radius_m,
            outer_radius_m,
            ..
        } => format!("ring table {inner_radius_m:.3} to {outer_radius_m:.3} m"),
        LightShape::Area { size_m: [w, h] } => format!("panel {w:.3} × {h:.3} m"),
        _ => "light".into(),
    };
    format!(
        "{shape}, {:.1} W, at ({:.3}, {:.3}, {:.3})",
        l.power_w, at.x, at.y, at.z
    )
}

fn run_suggest(cell: &Cell, request: &Request, output: Option<&Path>) -> Result<()> {
    let station = station(cell)?;
    let start = Instant::now();
    let found = etendue_light::suggest(&station, request, &|_| {}, &|| false)?;
    println!("now");
    print(&found.present);
    for (k, s) in found.suggestions.iter().enumerate() {
        println!(
            "\nsuggestion {}{}",
            k + 1,
            if s.better {
                ""
            } else {
                " (no better than now)"
            }
        );
        for l in &s.lights {
            println!("  {}", light(l));
        }
        print(&s.score);
        println!(
            "lights 1 cm off and 10 % brighter or darker: {:.1} to {:.1} % found",
            100.0 * s.share_range[0],
            100.0 * s.share_range[1]
        );
    }
    if !found.suggestions.iter().any(|s| s.better) {
        println!(
            "\nno clearly better light was found: something else probably limits the detection (blur, or the view's angle)"
        );
    }
    println!(
        "\n{} set-ups tried in {:.0} s",
        found.tried,
        start.elapsed().as_secs_f64()
    );
    if let Some(path) = output {
        write(path, serde_json::to_string_pretty(&found)?)?;
    }
    Ok(())
}

/// Run `etendue light`.
pub fn run(command: &LightCommand) -> Result<()> {
    match command {
        LightCommand::Score {
            cell,
            output,
            markers,
        } => run_score(cell, output.as_deref(), markers.as_deref()),
        LightCommand::Suggest {
            cell,
            max_lights,
            max_power,
            clear_radius,
            samples,
            seed,
            output,
        } => {
            let request = Request {
                max_lights: *max_lights,
                max_power_w: *max_power,
                clear_radius_m: *clear_radius,
                samples: *samples,
                seed: *seed,
                ..Request::default()
            };
            run_suggest(cell, &request, output.as_deref())
        }
    }
}
