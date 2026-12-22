//! What `etendue real …` prints.

use std::path::Path;

use etendue_cli::calibrate::Report;
use etendue_cli::real;
use etendue_synth::observe::ObservationNoise;

pub(super) fn print_replay(r: &real::ReplayReport) {
    println!(
        "{}: {} views replayed as {} (real: {}), cover model {:?}",
        r.dataset, r.views, r.workflow, r.real_workflow, r.cover.model
    );
    for c in &r.cameras {
        println!(
            "  {:<8} exposure {:.3e} s, white {:.1} black {:.1} DN (Michelson {:.3}), \
             {}/{} features, detection RMS {}",
            c.camera,
            c.exposure.exposure_s,
            c.white_dn,
            c.black_dn,
            c.michelson,
            c.features_detected,
            c.features_expected,
            c.detection_rms_px
                .map_or("—".to_owned(), |x| format!("{x:.4} px"))
        );
    }
    for line in r.first_pass.iter().flat_map(real::FirstPassSummary::lines) {
        println!("{line}");
    }
    match (&r.calibration, &r.calibration_error) {
        (Some(cal), _) => {
            println!(
                "replay reprojection RMS {:.4} px (real {:.4} px); hand-eye {:.4}° {:.4} mm",
                cal.residuals.rms_px, r.real.rms_px, cal.handeye[0], cal.handeye[1]
            );
            if let Some([e, t]) = cal.cover_thickness_m {
                println!("cover thickness {:.4} mm (cell {:.4} mm)", e * 1e3, t * 1e3);
            }
        }
        (None, error) => println!(
            "the replay's calibration failed: {}",
            error.as_deref().unwrap_or("unknown")
        ),
    }
    if let Some(s) = &r.station {
        let [lo, mid, hi] = s.target_height_m;
        println!(
            "station: target {:.3} / {:.3} / {:.3} m above the table, {} view(s) through it, \
             cameras look through the hole: {}",
            lo, mid, hi, s.views_through_table, s.looks_through_hole
        );
    }
    if let Some(c) = &r.closure {
        let handeye = match (
            c.handeye_invariant_mm,
            c.handeye_invariant_deg,
            &c.reference_camera,
        ) {
            (Some(m), Some(d), Some(r)) => format!(
                "{m:.4} mm, {d:.5}° without {r}'s principal-point turn (as calibrated {:.4} mm, \
                 {:.5}°)",
                c.handeye_mm, c.handeye_deg
            ),
            _ => format!("{:.4} mm, {:.5}°", c.handeye_mm, c.handeye_deg),
        };
        println!(
            "closure check: RMS {:.4} px, hand-eye {handeye}: {}",
            c.reprojection_rms_px,
            if c.pass { "PASS" } else { "FAIL" }
        );
    }
    for n in &r.notes {
        println!("note: {n}");
    }
}

pub(super) fn print_split_half(dataset: &str, s: &real::SplitHalf) {
    println!(
        "{dataset}: {} views, {}; planner noise {:.4} px{}, view scatter {:.2}",
        s.views,
        s.procedure,
        s.model.pixel_sigma_px,
        s.model.robot.map_or(String::new(), |r| format!(
            ", robot {:.3e} rad, {:.3e} m",
            r.rot_sigma_rad, r.trans_sigma_m
        )),
        s.model.view_scatter
    );
    for r in &s.splits {
        println!(
            "  split {:<12} {:>3} + {:<3} views: halves differ by {:.4} mm, predicted {:.4} mm ({:.2})",
            r.split,
            r.views[0],
            r.views[1],
            r.measured_mm,
            r.predicted_mm,
            r.measured_mm / r.predicted_mm
        );
    }
    for f in &s.failed {
        println!("  split left out: {f}");
    }
    let opt = |x: Option<f64>| x.map_or("—".to_owned(), |x| format!("{x:.4}"));
    println!(
        "system σ: planner {:.4} mm (exact robot poses {:.4}), real {} mm, split-half {:.4} mm",
        s.planner_mm,
        s.planner_exact_robot_mm,
        opt(s.real_mm),
        s.split_half_mm
    );
    if let (Some(w), Some(m)) = (s.white_model, s.planner_white_mm) {
        println!(
            "  white views and the run's robot error{} alone: {m:.4} mm",
            w.robot.map_or(String::new(), |r| format!(
                " ({:.3e} rad, {:.3e} m)",
                r.rot_sigma_rad, r.trans_sigma_m
            ))
        );
    }
    println!(
        "planner check: planner / split-half = {:.3} (within {:.0} %): {}",
        s.ratio(),
        real::P1 * 100.0,
        if s.pass() { "PASS" } else { "FAIL" }
    );
    println!(
        "parameters (RMS over each group): σ planner, real, split-half; real / planner, split-half / planner"
    );
    for g in s.groups() {
        println!(
            "  {:<28} {:>3} {:>10} {:>10} {:>10}   {:>5}  {:.2}",
            g.group,
            g.unit,
            opt(g.planner),
            opt(g.real),
            opt(g.split_half),
            g.real_ratio.map_or("—".to_owned(), |x| format!("{x:.2}")),
            g.split_ratio
        );
    }
}

/// The twin's size and the noise its observations get.
pub(super) fn print_twin(run: &Path, twin: &real::Twin, noise: &ObservationNoise) {
    let views = || twin.gt.captures.iter().flat_map(|c| &c.views);
    let stripe: usize = views()
        .flat_map(|v| &v.laser_points)
        .map(|s| s.points.len())
        .sum();
    println!(
        "twin of {} ({}): {} views, {} points{}; noise σ {:.4} px{}, robot {:.3e} rad, {:.3e} m",
        run.display(),
        twin.source.name(),
        twin.gt.captures.len(),
        views().map(|v| v.points.len()).sum::<usize>(),
        if stripe > 0 {
            format!(", {stripe} laser pixels")
        } else {
            String::new()
        },
        noise.pixel_sigma_px,
        if stripe > 0 {
            format!(", laser {:.4} px", noise.laser_sigma_px)
        } else {
            String::new()
        },
        noise.robot_rot_sigma_rad,
        noise.robot_trans_sigma_m,
    );
}

/// A JSON enum's name (`warn`, `view_outliers`).
pub(super) fn name(v: &impl serde::Serialize) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub(super) fn print(report: &Report) {
    let Some(summary) = &report.real else {
        return;
    };
    println!(
        "{} ({}): {} of {} views used",
        report.workflow, summary.topology, summary.usable_views, summary.total_views
    );
    for r in &summary.rejected {
        println!("  left out {} {}: {}", r.camera, r.image, r.reason);
    }
    for line in summary
        .first_pass
        .iter()
        .flat_map(real::FirstPassSummary::lines)
    {
        println!("{line}");
    }
    let sigma = |i: usize, label: &str| {
        let u = report.uncertainty.as_ref()?;
        let at = |l: &str| u.labels.iter().position(|x| x == l);
        let k = at(&format!("cam{i}.{label}")).or_else(|| at(label))?;
        u.sigma.get(k).copied()
    };
    for (i, cam) in report.estimate.cameras.iter().enumerate() {
        println!("camera {}:", cam.id);
        for (label, value) in ["fx", "fy", "cx", "cy"].iter().zip(cam.intrinsics) {
            match sigma(i, label) {
                Some(s) => println!("  {label} = {value:.3} ± {s:.3} px"),
                None => println!("  {label} = {value:.3} px"),
            }
        }
    }
    let r = &report.residuals;
    println!(
        "reprojection: mean {:.4} px, rms per axis {:.4} px, max {:.4} px over {} points",
        r.mean_px, r.rms_axis_px, r.max_px, r.count
    );
    if let Some(noise) = report.uncertainty.as_ref().and_then(|u| u.noise_px) {
        println!("  noise σ the residuals imply: {noise:.4} px");
    }
    let mut worst: Vec<_> = summary.views.iter().collect();
    worst.sort_by(|a, b| b.mean_px.total_cmp(&a.mean_px));
    for v in worst.iter().take(3) {
        println!(
            "  view {} {}: mean {:.4} px, max {:.4} px",
            v.view, v.camera, v.mean_px, v.max_px
        );
    }
    for l in &summary.lasers {
        println!(
            "laser {}: {} views, {} stripe pixels, rms {:.3} px from the line ({:.1} µm from the \
             plane), max {:.2} px",
            l.camera,
            l.views,
            l.pixels,
            l.rms_px,
            l.rms_m * 1e6,
            l.max_px
        );
    }
    if let Some(q) = &report.quality {
        println!("verdict: {}", name(&q.verdict));
        for c in q.checks.iter().filter(|c| name(&c.status) != "pass") {
            let camera = c.camera.map_or(String::new(), |i| format!(" camera {i}"));
            println!(
                "  {} {}{camera}: {}",
                name(&c.status),
                name(&c.kind),
                c.message
            );
        }
    }
}

pub(super) fn print_blur(r: &real::BlurReport) {
    println!(
        "{}: {} views, defocus at f/{}, render ratio {:.3}",
        r.dataset, r.views, r.f_number, r.render_ratio
    );
    if let Some(c) = &r.corrections {
        println!(
            "robot-pose corrections: median {:.3}° {:.2} mm, largest {:.3}° {:.2} mm",
            c.rotation_deg[0], c.translation_mm[0], c.rotation_deg[1], c.translation_mm[1]
        );
    }
    if let Some([t, n]) = r.cover {
        println!(
            "seen through the calibration's {:.2} mm cover (index {n}){}",
            t * 1e3,
            if r.blur_shifts {
                ", detections with its blur shifts"
            } else {
                ""
            }
        );
    }
    for g in &r.geometry {
        println!(
            "  {:<8} |detected − projected| median {:.3} px (recorded poses {:.3} px)",
            g.camera, g.median_px_corrected, g.median_px_recorded
        );
    }
    // Each value ± its Gauss–Newton error (features independent) / its view-clustered one.
    let sd = |e: &real::Estimate| {
        let f = |v: Option<f64>| v.map_or("—".to_owned(), |s| format!("{s:.3}"));
        format!("{}/{}", f(e.sigma), f(e.cluster_sigma))
    };
    for c in &r.cameras {
        println!(
            "  {:<8} {} features, σ {:.2} ({:.2}–{:.2}) px; m_p {:.2}±{}, focus {:.1}±{} mm, \
             ratio {:.3}±{}, floor {:.3}±{} px, azimuth {}; RMS {:.3} px, explained {:.2} \
             (at the calibrated tilt {:.3} px, {:.2}); plane {:.1}° (free {}); renders f/{:.2}",
            c.camera,
            c.features,
            c.sigma_px[1],
            c.sigma_px[0],
            c.sigma_px[2],
            c.pupil_magnification.value,
            sd(&c.pupil_magnification),
            c.focus_m.value * 1e3,
            {
                let f = |v: Option<f64>| v.map_or("—".to_owned(), |s| format!("{:.1}", s * 1e3));
                format!("{}/{}", f(c.focus_m.sigma), f(c.focus_m.cluster_sigma))
            },
            c.detector_ratio.value,
            sd(&c.detector_ratio),
            c.floor_sigma_px.value,
            sd(&c.floor_sigma_px),
            c.tilt_azimuth_deg
                .map_or("—".to_owned(), |a| format!("{:.1}±{}°", a.value, sd(&a))),
            c.rms_px,
            c.explained,
            c.calibrated_tilt[0],
            c.calibrated_tilt[1],
            c.focus_plane.tilt_deg,
            c.plane_angle_deg
                .map_or("—".to_owned(), |a| format!("{a:.1}° apart")),
            c.render.f_number
        );
        if !c.converged {
            eprintln!(
                "warning: camera `{}`'s fit stopped at an iteration cap: its values are where it \
                 stopped",
                c.camera
            );
        }
    }
    for u in &r.undetermined {
        eprintln!(
            "warning: camera `{}` ({} features) is not fitted: {}",
            u.camera, u.features, u.reason
        );
    }
}

pub(super) fn print_blur_comparison(c: &real::BlurComparison) {
    let opt = |v: Option<f64>, d: usize| v.map_or("—".to_owned(), |v| format!("{v:.d$}"));
    println!(
        "against the real run: {} views matched, ratios at f/{}",
        c.views_matched, c.f_number
    );
    for k in &c.cameras {
        println!(
            "  {:<8} σ median {:.3} / {:.3} px ({:+.1} %), matched {} RMS {:.3} px (mean {:+.3}); \
             detected {} / {} ({:+.1} %), map r pooled {} / per view min {} median {} ({} views), \
             count r {}, views lost {}; free planes apart {}; ratio {} / {} (render {}); residual \
             RMS {} / {} px",
            k.camera,
            k.sigma_median_px[0],
            k.sigma_median_px[1],
            100.0 * k.sigma_median_change,
            k.matched,
            k.matched_rms_px,
            k.matched_mean_px,
            k.detected[0],
            k.detected[1],
            100.0 * k.detected_change,
            opt(k.map_correlation, 3),
            opt(k.map_correlation_per_view.map(|m| m[0]), 3),
            opt(k.map_correlation_per_view.map(|m| m[1]), 3),
            k.map_views,
            opt(k.view_count_correlation, 3),
            k.views_lost,
            k.free_plane_angle_deg
                .map_or("—".to_owned(), |a| format!("{a:.1}°")),
            opt(k.detector_ratio[0], 3),
            opt(k.detector_ratio[1], 3),
            opt(k.replay_render_ratio, 3),
            opt(k.residual_rms_px[0], 3),
            opt(k.residual_rms_px[1], 3),
        );
    }
}

/// A station's rig in numbers.
pub(super) fn print_station(s: &real::StationSummary) {
    let spread = |s: &real::Spread| format!("{:.2} (from {:.2} to {:.2})", s.mean, s.min, s.max);
    println!(
        "{} camera(s), {} laser(s): pupils {} mm from the axis, tilted {}° to it",
        s.cameras,
        s.lasers,
        spread(&s.pupil_radius_mm),
        spread(&s.tilt_deg)
    );
    if let Some(change) = s.focal_change {
        println!(
            "stated optics: the focal lengths (px) move by up to {:.2} % (fx and fy become their geometric mean)",
            change * 100.0
        );
    }
    if let (Some(h), Some(o), Some(t)) =
        (&s.target_height_mm, &s.target_offset_mm, &s.target_tilt_deg)
    {
        println!(
            "the run's views: target centre {:.0} to {:.0} mm along the axis, up to {:.0} mm from it, tilted up to {:.1}°",
            h.min, h.max, o.max, t.max
        );
    }
    let Some(a) = &s.assembly else { return };
    let range = s.range_m.unwrap_or_default();
    println!(
        "lasers over {:.0} to {:.0} mm along the axis:",
        range[0] * 1e3,
        range[1] * 1e3
    );
    println!(
        "  stripes within {:.3}° of the image rows, triangulation {:.1}° to {:.1}°",
        a.max_stripe_angle_deg, a.triangulation_deg[0], a.triangulation_deg[1]
    );
    if let (Some(spread), Some(centre), Some(r)) =
        (a.side_spread, a.max_centre_offset_mm, a.inradius_mm)
    {
        println!(
            "  polygon: inradius {:.2} mm (sides within {:.2} %) to {:.2} mm ({:.2} %), centre within {:.3} mm of the axis",
            r[0],
            spread[0] * 100.0,
            r[1],
            spread[1] * 100.0,
            centre
        );
    }
    match a.visible_m {
        Some([near, far]) => println!(
            "  every camera sees its stripe from {:.0} to {:.0} mm",
            near * 1e3,
            far * 1e3
        ),
        None => println!("  no height at which every camera sees its stripe"),
    }
}

pub(super) fn print_noise(r: &real::NoiseReport) {
    println!(
        "{}: black level {:.1} DN ({:?}); σ from the fitted law at {}",
        r.dataset,
        r.black_level_dn,
        r.black_level_from,
        r.pooled
            .target
            .sigma_at
            .iter()
            .map(|s| format!("{:.0}", s.level_dn))
            .collect::<Vec<_>>()
            .join(" / ")
    );
    let frame = |name: &str, f: &real::FrameNoise| {
        let c = &f.codes;
        let sigma = f
            .sigma_at
            .iter()
            .map(|s| format!("{:.2}{}", s.sigma_dn, if s.within_bins { "" } else { "*" }))
            .collect::<Vec<_>>()
            .join(" / ");
        let fit = f.fit.as_ref().map_or("no fit".to_owned(), |p| {
            format!("a {:.3} DN², b {:.4} ({} bins)", p.a_dn2, p.b, p.bins)
        });
        let sensor = f.equivalent.as_ref().map_or(String::new(), |e| {
            format!(
                "; K {:.4} DN/e⁻, read {:.2} DN = {:.1} e⁻, top code at {:.0} e⁻",
                e.gain_dn_per_electron,
                e.read_noise_dn,
                e.read_noise_electrons,
                e.electrons_at_top_code
            )
        });
        let pixels: u64 = f.bins.iter().map(|b| b.pixels).sum();
        let whiteness = f
            .bins
            .iter()
            .map(|b| b.whiteness * b.pixels as f64)
            .sum::<f64>()
            / pixels.max(1) as f64;
        println!(
            "    {name}: {} frames, floor {} DN ({:.1} % at it), p1/p50/p99 {:?} DN, saturated \
             {:.4} % (at {} DN); σ {sigma} DN; {fit}{sensor}; whiteness {whiteness:.2}",
            c.frames,
            c.floor_dn,
            100.0 * c.at_floor,
            c.percentiles_dn,
            100.0 * c.saturated,
            c.ceiling_dn
        );
        if !f.versus_model.is_empty() {
            let ratios = f
                .versus_model
                .iter()
                .map(|v| format!("{:.0}: {:.2}", v.level_dn, v.ratio))
                .collect::<Vec<_>>()
                .join(", ");
            println!("      against the model (level: σ ratio) {ratios}");
        }
    };
    for c in r.cameras.iter().chain(std::iter::once(&r.pooled)) {
        println!("  {}", c.camera);
        frame("target", &c.target);
        if let Some(laser) = &c.laser {
            frame("laser", laser);
        }
    }
    for m in &r.model {
        let t = &m.template;
        let sigma = m
            .sigma_at
            .iter()
            .zip(&m.law_sigma_at)
            .map(|(s, law)| format!("{:.2} (law {law:.2})", s.sigma_dn))
            .collect::<Vec<_>>()
            .join(" / ");
        println!(
            "  model, {} frames: K {:.5} DN/e⁻, read {:.1} e⁻, black {:.1} DN; σ {sigma} DN",
            t.frame, t.gain_dn_per_electron, t.read_noise_electrons, t.black_level_dn
        );
    }
}
