//! Gate G28.2 (P28 step 2): a rendered cell against the radiosity solve of the same box.
//!
//! An empty closed 1 × 1 × 1 m cell of wall reflectance ρ = 0.56, 0.90 and 0.95, lit by four
//! cove strips (`area` lights, 10 × 800 mm, 30 mm from each wall and 100 mm under the ceiling,
//! facing up, 6π W together, so that the mean wall radiance is ρ/(1 − ρ)). The scene is a
//! `SceneSpec`; the job takes its walls and bounce limit from it (`job_enclosures`,
//! `scene_diffuse_bounces`), the reference its box and strips (`etendue_synth::cell`).
//!
//! - **Walls**: from the centre of the cell a camera looks at the centre of each of the six
//!   faces; the pixels whose ray meets the wall within [`WALL_PROBE_M`] of the face's centre are
//!   compared, pixel by pixel, with the radiance of the patch the same ray meets in the solve.
//! - **Targets**: two 40 mm Lambertian cards (ρ = 0.9), one level and facing up, one upright
//!   facing +x, each seen square on from 0.3 m; `π L / ρ` of the card's image against the
//!   solve's irradiance at five points of it. A card is in the render and not in the solve: it
//!   is small, so that its two sides take 1e-3 of what the walls absorb at ρ = 0.95, and it is
//!   in the cell only for its own shot (it waits under the floor otherwise).
//!
//! Each within [`G28_2_TOLERANCE`]. Reported, not gated: every wall probe against the solve's
//! final gather at each pixel's wall point (`gathered_radiance`) as well; the wall just above a
//! strip, 10 to 90 mm over it (the solve's radiance is constant on a patch, the wall's is not);
//! the solve on half the patches;
//! and the render at ρ = 0.95 with fewer diffuse bounces than the job asks for.
//!
//! ```bash
//! cargo test --release -p etendue-cli --test g28_2_enclosure -- --ignored --nocapture
//! ```
//!
//! The walls are path-traced (`EnclosureLight::PathTraced`); G29.2 renders the same cell by
//! final gather (`g29_2_final_gather.rs`).
//!
//! `ETENDUE_G24_REUSE=1` reads the EXRs of an earlier run instead of rendering again;
//! `ETENDUE_G24_SAMPLES` overrides the samples per pixel.

mod g24;
mod g28;

use std::f64::consts::PI;

use etendue_synth::images::read_exr_combined;
use etendue_synth::job::{EnclosureLight, bounce_residual, scene_diffuse_bounces};
use etendue_synth::{CanonicalCamera, PixelCentre};
use g24::{out_dir, render, samples};
use g28::{CARD_RHO, DIVISIONS, POWER_W, SIZE, cell, cell_job, probes, read, solve};

const G28_2_TOLERANCE: f64 = 0.03;

#[test]
#[ignore = "a gate: renders with Blender (local)"]
fn g28_2_a_rendered_cell_against_its_radiosity() {
    let spp = samples(1024);
    let wide = CanonicalCamera::pinhole(160.0, [160, 160], PixelCentre::Integer);
    let tele = CanonicalCamera::pinhole(800.0, [160, 160], PixelCentre::Integer);
    let probes = probes();
    println!(
        "G28.2: a closed {SIZE} m cell, four cove strips ({POWER_W:.3} W), {spp} samples/px, \
         reference on {DIVISIONS}³ patches"
    );
    let mut worst = 0.0_f64;
    for rho in [0.56, 0.90, 0.95] {
        let scene = cell(rho);
        let bounces = scene_diffuse_bounces(&scene).unwrap();
        let job = cell_job(
            &scene,
            &probes,
            spp,
            None,
            EnclosureLight::PathTraced,
            [&wide, &tele],
        );
        let dir = out_dir(&format!("g28_2/rho{:02}", (rho * 100.0_f64).round() as u32));
        let started = std::time::Instant::now();
        render(&job, &dir);
        let seconds = started.elapsed().as_secs_f64();
        let (solved, coarse) = (solve(&scene, DIVISIONS), solve(&scene, DIVISIONS / 2));
        println!(
            "ρ = {rho}: {bounces} diffuse bounces (residual {:.1e}), rendered in {seconds:.0} s; \
             solve: {} sweeps, bound {:.1e}, direct light {:+.2e} of the power, mean wall \
             radiance {:.5} (cavity {:.5})",
            bounce_residual(rho, bounces),
            solved.iterations(),
            solved.error_bound(),
            solved.direct_balance(),
            solved.mean_radiance(),
            rho / (1.0 - rho),
        );
        println!(
            "  {:<11} {:>5} {:>10} {:>10} {:>9} {:>8} {:>9} {:>10} {:>9}",
            "probe", "px", "render", "reference", "error", "SE", "8³ − 16³", "gathered", "error"
        );
        for (k, probe) in probes.iter().enumerate() {
            let img = read_exr_combined(&dir.join(format!("exr/p{k}.exr"))).unwrap();
            let canonical = if probe.wide { &wide } else { &tele };
            let r = read(probe, &img, canonical, &solved);
            let half = read(probe, &img, canonical, &coarse);
            if probe.gated {
                worst = worst.max(r.error().abs());
            }
            // A card reads irradiance: π L / ρ.
            let scale = if probe.card.is_some() {
                PI / CARD_RHO
            } else {
                1.0
            };
            println!(
                "  {:<11} {:>5} {:>10.5} {:>10.5} {:>+8.3}% {:>7.3}% {:>+8.3}% {:>21}{}",
                probe.name,
                r.pixels,
                scale * r.rendered,
                scale * r.reference,
                100.0 * r.error(),
                100.0 * r.se,
                100.0 * (half.reference / r.reference - 1.0),
                r.gathered.map_or(String::new(), |g| format!(
                    "{g:>10.5} {:>+8.3}%",
                    100.0 * (r.rendered / g - 1.0)
                )),
                if probe.gated { "" } else { "  (reported)" }
            );
        }
    }

    // The bounce limit: the x_max wall at ρ = 0.95 with fewer diffuse bounces than the job asks.
    let rho = 0.95;
    let scene = cell(rho);
    let solved = solve(&scene, DIVISIONS);
    let asked = scene_diffuse_bounces(&scene).unwrap();
    println!("bounce limit at ρ = {rho} (the x_max wall; the job asks for {asked}):");
    println!(
        "  {:>7} {:>10} {:>10} {:>10} {:>8} {:>12}",
        "bounces", "render", "reference", "ratio", "SE", "1 − ρ^(N+1)"
    );
    for n in [4, 8, 16, 32, 64, 128, asked] {
        let job = cell_job(
            &scene,
            &probes[1..2],
            spp,
            Some(n),
            EnclosureLight::PathTraced,
            [&wide, &tele],
        );
        let dir = out_dir(&format!("g28_2/bounces{n:04}"));
        render(&job, &dir);
        let img = read_exr_combined(&dir.join("exr/p0.exr")).unwrap();
        let r = read(&probes[1], &img, &wide, &solved);
        println!(
            "  {:>7} {:>10.5} {:>10.5} {:>10.4} {:>7.3}% {:>12.4}",
            n,
            r.rendered,
            r.reference,
            r.rendered / r.reference,
            100.0 * r.se,
            1.0 - bounce_residual(rho, n)
        );
    }
    println!(
        "  worst gated error {:.3}% (gate {:.0}%): {}",
        100.0 * worst,
        100.0 * G28_2_TOLERANCE,
        if worst <= G28_2_TOLERANCE {
            "PASS"
        } else {
            "FAIL"
        }
    );
    assert!(worst <= G28_2_TOLERANCE, "{worst}");
}
