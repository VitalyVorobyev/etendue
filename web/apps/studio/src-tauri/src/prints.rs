//! A ring grid as it is printed, for the studio's 3-D view and camera previews.
//!
//! The browser kernel (`@etendue/wasm`) draws a ring grid's code bands blank: only the
//! `ringgrid` crate knows its codewords, and it stays out of the wasm graph (ADR 0001 amendment
//! of 2026-10-19). The shell has it through `etendue_cli::prints`, the print the Blender render
//! and the detection use, so it hands the studio that print's mesh: the same `TargetMesh` the
//! render draws (`etendue_synth::target_mesh`), on the same paper (`paper_margin_m`).

use anyhow::{Context, Result};
use etendue_scene::{TargetGeometry, TargetSpec};
use etendue_synth::job::paper_margin_m;
use etendue_synth::target_mesh::{TargetMesh, target_mesh};

/// The printed mesh of `target`, codewords included; `None` for a target that is not a ring
/// grid board.
///
/// # Errors
///
/// If the ring grid is one `ringgrid` refuses.
pub fn printed_mesh(target: &TargetSpec) -> Result<Option<TargetMesh>> {
    let TargetGeometry::Board { board } = &target.geometry else {
        return Ok(None);
    };
    let Some(print) = etendue_cli::prints::ring_print(board)
        .with_context(|| format!("target `{}`", target.id))?
    else {
        return Ok(None);
    };
    let margin = paper_margin_m(target, Some(&print));
    Ok(Some(target_mesh(&print.layout(margin))))
}

/// The printed mesh of a ring grid target, as the render draws it (module docs).
#[tauri::command]
pub(crate) fn ring_print_mesh(target: TargetSpec) -> Result<Option<TargetMesh>, String> {
    printed_mesh(&target).map_err(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(json: serde_json::Value) -> TargetSpec {
        serde_json::from_value(json).unwrap()
    }

    #[test]
    fn a_coded_ring_grid_prints_its_code_bands() {
        let board = target(serde_json::json!({
            "id": "board",
            "parent": "world",
            "parent_se3_self": { "rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0] },
            "geometry": { "type": "board", "board": {
                "kind": "ringgrid", "pitch_m": 0.008, "rows": 3, "long_row_cols": 4,
                "marker_outer_radius_m": 0.0024, "marker_inner_radius_m": 0.0012,
                "marker_ring_width_m": 0.0004
            } }
        }));
        let printed = printed_mesh(&board).unwrap().unwrap();
        // The browser kernel's preview: the same rings with every code band blank.
        let TargetGeometry::Board { board: spec } = &board.geometry else {
            unreachable!()
        };
        let preview = etendue_synth::ringgrid::preview_layout(spec)
            .unwrap()
            .unwrap();
        let blank = target_mesh(&preview);
        assert_eq!(printed.dark.len(), printed.triangles.len());
        // Real codewords cut the bands into runs of ink and paper: more triangles than blank bands.
        assert_ne!(printed.triangles.len(), blank.triangles.len());
        assert!(printed.dark.iter().any(|d| *d) && printed.dark.iter().any(|d| !*d));
    }

    #[test]
    fn another_target_has_no_print() {
        let chess = target(serde_json::json!({
            "id": "board",
            "parent": "world",
            "parent_se3_self": { "rotation": [0.0, 0.0, 0.0, 1.0], "translation": [0.0, 0.0, 0.0] },
            "geometry": { "type": "rectangle", "width": 0.1, "height": 0.1 }
        }));
        assert!(printed_mesh(&chess).unwrap().is_none());
    }
}
