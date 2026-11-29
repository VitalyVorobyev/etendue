"""The G1.3 measurement report (Markdown) of ``build.py --report``."""

from __future__ import annotations

import datetime as dt
import importlib.metadata
import platform
import subprocess
from pathlib import Path


def _git(args: list[str], cwd: Path) -> str:
    out = subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True, text=True)
    return out.stdout.strip()


def write_report(path: Path, results: list, command: str, tolerance_m: float, repo_root: Path) -> bool:
    """Write the G1.3 report for ``results`` (build.py's ``RobotResult``s); True when it passes."""
    worst = max((r.max_error_m for res in results for r in res.rows), default=0.0)
    passed = worst <= tolerance_m
    etendue = _git(["describe", "--always", "--dirty"], repo_root)
    versions = {
        "python": platform.python_version(),
        **{pkg: importlib.metadata.version(pkg) for pkg in ("trimesh", "pycollada", "numpy", "lxml", "xacro", "pyyaml")},
        "git": _git(["--version"], repo_root).removeprefix("git version "),
    }
    lines = [
        "# G1.3 — Robot asset mesh round-trip",
        "",
        f"- Date: {dt.date.today().isoformat()}",
        f"- etendue commit: `{etendue}` (`git describe --always --dirty` at measurement time)",
        f"- Result: **{'PASS' if passed else 'FAIL'}** — overall max abs vertex error {worst:.3e} m "
        f"(gate ≤ {tolerance_m:.0e} m)",
        "",
        "## Criterion",
        "",
        "Ticket P1-2 (docs/pivot/PLAN.md §5): per-mesh vertex positions round-trip within ≤ 1e-6 m of",
        "the source mesh. For every link GLB written by `tools/robot-assets/build.py`, the GLB is",
        "reloaded from disk with trimesh (`process=False`) and each face corner's position (GLB node",
        "transform applied) is compared with the same corner of the source mesh, freshly reloaded and",
        "transformed by the URDF `<visual><origin>`, mesh `scale` and COLLADA node transform / `<unit>`.",
        "The expected positions use a separate code path from the builder (explicit Rz·Ry·Rx matrices,",
        "unit read with pycollada instead of lxml). Face counts and corner order must match exactly;",
        "the value reported is the max absolute coordinate difference in metres.",
        "",
        "Source precision: pycollada hard-codes float32 when parsing `<float_array>` and node",
        "transforms, which would quantise the source before the comparison and hide that error. Both",
        "the builder and the gate therefore parse COLLADA in float64 (see `collada_float64` in",
        "`build.py`), and the gate additionally asserts that every loaded source vertex is an exact",
        "row of a POSITION `<float_array>` parsed from the XML text with lxml. The only remaining",
        "error is the single float32 rounding of glTF positions (half-ULP ≈ 3e-8 m at 0.5 m).",
        "",
        "## Pinned sources",
        "",
        "| Robot | Repository | Revision | URDF root | base_link -> tcp_link |",
        "|---|---|---|---|---|",
    ]
    for res in results:
        local = " — **local only**" if res.local else ""
        lines.append(
            f"| `{res.id}` ({res.name}){local} | {res.repository} | `{res.revision}` | `{res.root_link}` "
            f"| `{res.base_link}` -> `{res.tcp_link}` |"
        )
    lines += [
        "",
        "Base frame: robot.json `base_link` is the REP-199 `base` link, the frame the controller",
        "reports TCP poses in (ADR 0002). For UR5e it is `base_link`·Rz(π), a fixed-joint sibling of",
        "the arm; for the ABB arm it is identical to `base_link`. The igus ReBeL and the FAIRINO FR5",
        "descriptions have no `base` link; their `base_link` is the controller frame. The GLBs are in",
        "each link's own frame, so this choice does not affect G1.3.",
        "",
        "The meshes are git-ignored (licence permits redistribution, but they are regenerated",
        "byte-identically from the pinned SHAs instead of being committed). A **local only** robot",
        "has no redistribution licence: nothing of it is committed or bundled; it is built with",
        "`--include-local` into the git-ignored `assets/robots-local/`, and its rows here are the",
        "gate run on the measuring machine.",
        "",
        "## Per-mesh results",
        "",
    ]
    for res in results:
        robot_worst = max((r.max_error_m for r in res.rows), default=0.0)
        lines += [
            f"### `{res.id}` — max {robot_worst:.3e} m (URDF root link: `{res.root_link}`)",
            "",
            "| Link | Source mesh (repo-relative) | Source vertices | GLB vertices (welded) | Max abs error (m) |",
            "|---|---|---:|---:|---:|",
        ]
        for r in res.rows:
            lines.append(f"| `{r.link}` | `{r.source}` | {r.source_vertices} | {r.glb_vertices} | {r.max_error_m:.3e} |")
        lines.append("")
    lines += [
        "Source vertices are counted as trimesh loads them (`process=False`; COLLADA triangles are",
        "unshared, three vertices per face). GLB vertices are after exact welding of identical",
        "position+normal+UV rows.",
        "",
        "## Tool versions",
        "",
        *[f"- {k}: {v}" for k, v in versions.items()],
        "",
        "## Reproduce",
        "",
        "```bash",
        command,
        "```",
        "",
    ]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines))
    return passed
