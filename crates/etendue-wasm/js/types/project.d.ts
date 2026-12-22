/**
 * DO NOT EDIT: generated from schemas/*.schema.json by `bun run generate:types` (in web/).
 * The source of truth is the Rust types (`etendue-scene`, `etendue-cli::calibrate`).
 */

/**
 * `etendue-project.json`.
 */
export interface ProjectManifest {
  /**
   * The cell folders, each holding `scene.json` and usually `scenario.json`.
   */
  cells?: string[];
  defaults?: ProjectDefaults;
  /**
   * What the project is to find out or to build, for whoever opens it. This and the four
   * fields after it need no version bump: a manifest without them reads, and is written, as
   * before.
   */
  goal?: string | null;
  /**
   * What the project is.
   */
  name: string;
  /**
   * What is still open.
   */
  next?: string | null;
  /**
   * What came out of it so far.
   */
  outcome?: string | null;
  /**
   * The cell to look at first, one of `cells`: the project's current answer.
   */
  recommended?: string | null;
  /**
   * Robots that come with the project: folders holding `robot.json`.
   */
  robots?: string[];
  /**
   * What people call a cell, by its folder in `cells`; a cell without a title goes by its
   * folder.
   */
  titles?: {
    [k: string]: string;
  };
  /**
   * Format version, [`PROJECT_VERSION`].
   */
  version: number;
}
/**
 * What new things are made from.
 */
export interface ProjectDefaults {
  /**
   * A camera design (`cameras/<id>`).
   */
  camera?: string | null;
  /**
   * A laser part (`lasers/<id>`).
   */
  laser?: string | null;
  /**
   * A target part (`targets/<id>`).
   */
  target?: string | null;
}
