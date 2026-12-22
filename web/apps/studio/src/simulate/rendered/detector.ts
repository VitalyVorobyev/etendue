/**
 * The Detector panel's settings: which ones a target's detector takes, and how one is read from
 * and written to calibration-rs's `[detector]` section. The defaults shown are the shell's
 * (`thresholds`) or calibration-rs 1.5.0's documented ones; the section a detection starts from is the shell's (`default_detector`).
 * Left out are the options that change no detected position (the covariances, the blur
 * measurement), and the second pass through a calibrated lens, which needs a calibration.
 */

import type { CornerRefiner, DefaultDetector, DetectorSection } from "../../kernel/native";

export type RefinerName = "saddle_point" | "radon_locator" | "center_of_mass";
type Corners = NonNullable<DetectorSection["chess_corners"]>;

export const refinerName = (r: CornerRefiner): RefinerName => Object.keys(r)[0] as RefinerName;

/** A number the detector takes: absent, it is the detector's default. */
export interface NumberSetting {
  name: string;
  title: string;
  unit: string;
  fallback: number;
  min: number;
  max?: number;
  value: number | null;
  /** The section with the value set, or left to the default (`null`). */
  set: (v: number | null) => DetectorSection;
}

/** `o` with `key` set to `v`, or without it. */
function put<T extends object, K extends keyof T>(o: T, key: K, v: T[K] | null): T {
  const { [key]: _, ...rest } = o;
  return (v === null ? rest : { ...rest, [key]: v }) as T;
}

/** Find corners with `strategy`: the refiners of ChESS alone go with it. */
export function withStrategy(section: DetectorSection, strategy: "chess" | "radon"): DetectorSection {
  const c = section.chess_corners ?? {};
  const { refiner, threshold_value: _, ...rest } = c;
  // The threshold's scale is the strategy's own, and Radon takes the saddle point only.
  const keep = refiner !== undefined && (strategy === "chess" || "saddle_point" in refiner);
  return { ...section, chess_corners: { ...rest, strategy, ...(keep && { refiner }) } };
}

/** Place corners with `name` at its defaults; `null`: the strategy's own localizer. */
export function withRefiner(section: DetectorSection, name: RefinerName | null): DetectorSection {
  const refiner = name === null ? null : ({ [name]: {} } as CornerRefiner);
  return { ...section, chess_corners: put(section.chess_corners ?? {}, "refiner", refiner) };
}

/** Estimate a ring grid's centres with `method`. */
export function withCentres(section: DetectorSection, method: "ellipse" | "photometric"): DetectorSection {
  return { ...section, ringgrid: { ...section.ringgrid, center_method: method } };
}

/** What a corner left without a Radon corner does. */
export function withUnmatched(section: DetectorSection, on_unmatched: "drop" | "keep_chess"): DetectorSection {
  const c = section.chess_corners ?? {};
  if (!c.refiner || !("radon_locator" in c.refiner)) return section;
  const refiner = { radon_locator: { ...c.refiner.radon_locator, on_unmatched } };
  return { ...section, chess_corners: { ...c, refiner } };
}

function refinerNumbers(section: DetectorSection, c: Corners): NumberSetting[] {
  const refiner = c.refiner;
  if (!refiner) return [];
  if ("saddle_point" in refiner) {
    const p = refiner.saddle_point;
    const of = (key: keyof typeof p, rest: Omit<NumberSetting, "value" | "set">): NumberSetting => ({
      ...rest,
      value: p[key] ?? null,
      set: (v) => ({ ...section, chess_corners: { ...c, refiner: { saddle_point: put(p, key, v) } } }),
    });
    return [
      of("radius", {
        name: "fit radius",
        title: "Half-size of the patch the saddle is fitted to",
        unit: "px",
        fallback: 2,
        min: 1,
        max: 16,
      }),
      of("max_offset", {
        name: "largest move",
        title: "The farthest the fit may move a corner; beyond it the corner keeps its first position",
        unit: "px",
        fallback: 1.5,
        min: 0,
        max: 16.5,
      }),
      of("det_margin", {
        name: "saddle margin",
        title:
          "How clearly the fitted surface must be a saddle (its Hessian's determinant, grey levels per px², squared)",
        unit: "",
        fallback: 1e-3,
        min: 0,
      }),
      of("min_abs_det", {
        name: "smallest curvature",
        title: "The smallest determinant of an accepted fit",
        unit: "",
        fallback: 1e-4,
        min: 0,
      }),
    ];
  }
  if ("radon_locator" in refiner) {
    const p = refiner.radon_locator;
    const of = (
      key: "max_distance_px" | "threshold_value",
      rest: Omit<NumberSetting, "value" | "set">,
    ): NumberSetting => ({
      ...rest,
      value: p[key] ?? null,
      set: (v) => ({ ...section, chess_corners: { ...c, refiner: { radon_locator: put(p, key, v) } } }),
    });
    return [
      of("max_distance_px", {
        name: "search distance",
        title: "How far the Radon corner may lie from the ChESS corner it places",
        unit: "px",
        fallback: 1,
        min: 0.05,
        max: 4,
      }),
      of("threshold_value", {
        name: "Radon floor",
        title: "The weakest Radon corner taken, as a share of the frame's strongest",
        unit: "",
        fallback: 0.05,
        min: 0.001,
        max: 1,
      }),
    ];
  }
  return [];
}

/** The numbers `section` has for a target of the kind `target` describes. */
export function numberSettings(target: DefaultDetector, section: DetectorSection): NumberSetting[] {
  if (target.cornersOnly) return [];
  if (target.kind === "ringgrid") {
    const r = section.ringgrid ?? {};
    return [
      {
        name: "minimum confidence",
        title: "Markers the detector is less sure of are dropped (0 to 1)",
        unit: "",
        fallback: 0.03,
        min: 0,
        max: 1,
        value: r.min_confidence ?? null,
        set: (v) => ({ ...section, ringgrid: put(r, "min_confidence", v) }),
      },
    ];
  }
  const c = section.chess_corners ?? {};
  const radon = c.strategy === "radon";
  return [
    {
      name: "response threshold",
      title: radon
        ? "The weakest corner kept, as a share of the frame's strongest"
        : "The weakest corner response kept; lower finds fainter corners, and more false ones",
      unit: "",
      fallback: radon ? target.thresholds.radon : target.thresholds.chess,
      min: radon ? 0.001 : 0,
      ...(radon && { max: 1 }),
      value: c.threshold_value ?? null,
      set: (v) => ({ ...section, chess_corners: put(c, "threshold_value", v) }),
    },
    {
      name: "minimum strength",
      title: "The weakest corner that joins the grid; 0 keeps every one, for small or soft images",
      unit: "",
      fallback: 33,
      min: 0,
      value: c.min_corner_strength ?? null,
      set: (v) => ({ ...section, chess_corners: put(c, "min_corner_strength", v) }),
    },
    ...refinerNumbers(section, c),
  ];
}

const CENTRES = { ellipse: "ellipse centres", photometric: "photometric centres" } as const;
export const REFINERS: Record<RefinerName, string> = {
  saddle_point: "saddle point",
  radon_locator: "Radon locator",
  center_of_mass: "centre of mass",
};

/** `section` in a few words: how points are found and placed, and the numbers changed. */
export function detectorText(target: DefaultDetector, section: DetectorSection): string {
  const changed = numberSettings(target, section)
    .filter((n) => n.value !== null)
    .map((n) => `${n.name} ${n.value}${n.unit && ` ${n.unit}`}`);
  if (target.kind === "ringgrid") {
    return [CENTRES[section.ringgrid?.center_method ?? "ellipse"], ...changed].join(", ");
  }
  const c = section.chess_corners ?? {};
  const placed = c.refiner ? REFINERS[refinerName(c.refiner)] : "own localizer";
  const kept =
    c.refiner && "radon_locator" in c.refiner && c.refiner.radon_locator.on_unmatched === "keep_chess"
      ? ["unmatched kept"]
      : [];
  return [`${c.strategy === "radon" ? "Radon" : "ChESS"} + ${placed}`, ...changed, ...kept].join(", ");
}
