/**
 * The 3-D view's studio backdrop (`backdropShade.ts`): a floor under the cell, lit like everything
 * else and taking the key light's shadows, that fades into a sweep graded from the horizon up, in
 * the theme's shades. Both are on the gizmo layer: the camera previews do not draw them, and the
 * scene document has no floor. The sweep is drawn first, as a sky is, writing no depth (the view's
 * occlusion leaves it out); the floor reaches past the far plane at the horizon's shade, so it
 * ends in no line.
 */

import type { BakedScenario, SceneSpec } from "@etendue/wasm";
import { useSceneColors } from "@vitavision/three-react";
import { GIZMO_LAYER } from "@vitavision/three";
import { useEffect, useMemo } from "react";
import {
  BackSide,
  BufferAttribute,
  CircleGeometry,
  Color,
  MeshBasicMaterial,
  MeshStandardMaterial,
  type Object3D,
  SphereGeometry,
  type WebGLProgramParametersWithUniforms,
} from "three";

import { sceneBounds } from "./keyLight";
import { BACKDROP_RADIUS, BACKDROPS, type Backdrop, floorFade, radianceFor, sweepShade } from "./backdropShade";

/** The floor's radius (m), past the view's far plane (100 m). */
const FLOOR_RADIUS = 150;

/** The sweep's vertex colours: each vertex's radiance (before the exposure) for its height. */
function sweepGeometry(b: Backdrop): SphereGeometry {
  // The upper half only: nothing of it lies under the floor to show through at grazing angles.
  const g = new SphereGeometry(BACKDROP_RADIUS, 64, 16, 0, 2 * Math.PI, 0, Math.PI / 2);
  g.rotateX(Math.PI / 2);
  const pos = g.getAttribute("position");
  const colors = new Float32Array(pos.count * 3);
  for (let i = 0; i < pos.count; i++) {
    const L = radianceFor(sweepShade(b, pos.getZ(i) / BACKDROP_RADIUS));
    colors.set([L, L, L], 3 * i);
  }
  g.setAttribute("color", new BufferAttribute(colors, 3));
  return g;
}

/** The floor's fade, shared by its compiled shader and the component. */
interface Fade {
  colour: { value: Color };
  inner: { value: number };
  outer: { value: number };
}

/** A matte floor whose colour fades, by the distance from its centre, into `fade.colour` (radiance, before the exposure). */
function floorMaterial(fade: Fade): MeshStandardMaterial {
  // Pushed back further than an enclosure's floor, so one standing on this floor shows its own.
  const m = new MeshStandardMaterial({
    roughness: 1,
    metalness: 0,
    // A slope factor would push it far back at grazing angles, behind the sweep's rim.
    polygonOffset: true,
    polygonOffsetFactor: 0,
    polygonOffsetUnits: 4,
  });
  m.onBeforeCompile = (shader: WebGLProgramParametersWithUniforms) => {
    shader.uniforms["backdropFade"] = fade.colour;
    shader.uniforms["backdropInner"] = fade.inner;
    shader.uniforms["backdropOuter"] = fade.outer;
    shader.vertexShader = shader.vertexShader
      .replace("#include <common>", "#include <common>\nvarying vec2 vBackdropXY;")
      .replace("#include <begin_vertex>", "#include <begin_vertex>\nvBackdropXY = position.xy;");
    shader.fragmentShader = shader.fragmentShader
      .replace(
        "#include <common>",
        "#include <common>\nvarying vec2 vBackdropXY;\nuniform vec3 backdropFade;\nuniform float backdropInner;\nuniform float backdropOuter;",
      )
      .replace(
        "#include <opaque_fragment>",
        "#include <opaque_fragment>\ngl_FragColor.rgb = mix(gl_FragColor.rgb, backdropFade, smoothstep(backdropInner, backdropOuter, length(vBackdropXY)));",
      );
  };
  m.customProgramCacheKey = () => "etendue-backdrop-floor";
  return m;
}

/**
 * Set the floor's albedo and fade, and the sweep's level, for `backdrop` under `exposure`, the
 * fade starting past a cell of radius `cellRadius`.
 */
function shade(
  m: { floor: MeshStandardMaterial; fade: Fade; sweep: MeshBasicMaterial },
  backdrop: Backdrop,
  exposure: number,
  cellRadius: number,
): void {
  const k = 1 / Math.max(exposure, 1e-9);
  const { inner, outer } = floorFade(cellRadius);
  m.floor.color.setScalar(backdrop.floor);
  m.fade.colour.value.setScalar(radianceFor(backdrop.horizon) * k);
  m.fade.inner.value = inner;
  m.fade.outer.value = outer;
  m.sweep.color.setScalar(k);
}

/** Whether the page's theme is light (its ground, the viewport's background token, is light). */
function useLightTheme(): boolean {
  const { background } = useSceneColors();
  return useMemo(() => {
    const hsl = { h: 0, s: 0, l: 0 };
    new Color(background).getHSL(hsl);
    return hsl.l > 0.5;
  }, [background]);
}

/**
 * The backdrop under the cell of `scene` over `baked`, its floor at `z` (world), centred on the
 * cell; drawn at its shades under `exposure`.
 */
export function ViewBackdrop({
  scene,
  baked,
  z,
  exposure,
}: {
  scene: SceneSpec;
  baked: BakedScenario;
  z: number;
  exposure: number;
}) {
  const light = useLightTheme();
  const backdrop = BACKDROPS[light ? "light" : "dark"];
  const bounds = useMemo(() => sceneBounds(scene, baked, 0), [scene, baked]);
  const fade = useMemo<Fade>(() => ({ colour: { value: new Color() }, inner: { value: 2 }, outer: { value: 8 } }), []);
  const floor = useMemo(() => floorMaterial(fade), [fade]);
  // Out past the view's far plane: the floor never ends in a step of depth, which the view's
  // occlusion would outline at the horizon. Past the sweep it draws the horizon's shade, as the
  // sweep does there.
  const floorGeometry = useMemo(() => new CircleGeometry(FLOOR_RADIUS, 96), []);
  const sweep = useMemo(() => sweepGeometry(backdrop), [backdrop]);
  const sweepMaterial = useMemo(
    () => new MeshBasicMaterial({ vertexColors: true, side: BackSide, fog: false, depthWrite: false }),
    [],
  );

  useEffect(() => () => floor.dispose(), [floor]);
  useEffect(() => () => floorGeometry.dispose(), [floorGeometry]);
  useEffect(() => () => sweep.dispose(), [sweep]);
  useEffect(() => () => sweepMaterial.dispose(), [sweepMaterial]);

  useEffect(
    () => shade({ floor, fade, sweep: sweepMaterial }, backdrop, exposure, bounds.radius),
    [floor, fade, sweepMaterial, backdrop, exposure, bounds],
  );

  const [cx, cy] = bounds.centre;
  // On the gizmo layer, and never cut by the section view.
  const onView = (o: Object3D | null) => {
    o?.layers.set(GIZMO_LAYER);
    if (o) o.userData.noSection = true;
  };
  return (
    <group position={[cx, cy, z - 5e-4]}>
      <mesh ref={onView} geometry={floorGeometry} material={floor} raycast={() => undefined} receiveShadow />
      <mesh ref={onView} geometry={sweep} material={sweepMaterial} raycast={() => undefined} renderOrder={-1} />
    </group>
  );
}
