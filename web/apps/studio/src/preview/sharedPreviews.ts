/**
 * Every camera preview through one WebGL context. A browser gives a page a handful of contexts
 * (and drops the oldest past that), so a wall of six live cameras beside the 3-D view cannot
 * each hold its own, as `@vitavision/three-react`'s `SensorImage` does. Here one renderer, on a
 * canvas of its own, draws each preview in turn:
 *
 * 1. the scene through the camera's canonical pinhole, in linear half floats
 *    (`@vitavision/three`'s `SensorView`, `precision: "half"`);
 * 2. resampled through the camera's remap LUT (the kernel's, `session.remap`) into a linear
 *    image at the camera's resolution — distortion and sensor tilt are the calibrated model's;
 * 3. exposed (`lighting/store.ts`: a laser frame for its stripes) and tone-mapped with three.js's
 *    neutral curve — linear up to near the white, as a sensor is, unlike the 3-D view's filmic one —
 *    onto the renderer's canvas, then copied into the preview's own 2-D canvas. In a laser frame the
 *    station's light is dimmed for the draw only (`lighting/previewScale.ts`).
 *
 * The 3-D view's display aids stay out of the image: its key light and floor are on the gizmo
 * layer, which a sensor does not see; its room environment is lifted off the scene and what it
 * dressed in a view finish is put back in its physical material for the length of a draw
 * (`lighting/viewFinish.ts`); this renderer keeps no shadow map.
 *
 * A preview redraws only when its playhead's sample, the scene or the lighting changed, and
 * only while it is on screen; a frame draws as many as fit in its budget, the stalest first.
 */

import { type CanonicalPinhole, type FrameTreeRuntime, type RemapTable, SensorView } from "@vitavision/three";
import {
  type BufferGeometry,
  Color,
  type ColorRepresentation,
  DoubleSide,
  HalfFloatType,
  Light,
  type Material,
  Mesh,
  NeutralToneMapping,
  type Object3D,
  OrthographicCamera,
  PlaneGeometry,
  Scene,
  ShaderMaterial,
  Vector2,
  WebGLRenderTarget,
  WebGLRenderer,
} from "three";

import { scaleForPreview } from "../lighting/previewScale";
import { physicalForPreview } from "../lighting/viewFinish";
import { exposureOf, lighting, stationScale } from "../lighting/store";
import { runBeforeDraw } from "./beforeDraw";

/** What a preview reads its sample from. */
export interface SampleSource {
  get(): number;
}

export interface PreviewOptions {
  runtime: FrameTreeRuntime;
  /** The camera's frame (a CV camera frame). */
  frame: string;
  canonical: CanonicalPinhole;
  lut: RemapTable;
  playhead: SampleSource;
  /** The 2-D canvas the preview is copied into, `lut.width × lut.height` pixels. */
  canvas: HTMLCanvasElement;
  /** Colour where the camera sees nothing the scene draws (and outside its LUT). */
  background: ColorRepresentation;
}

export interface PreviewHandle {
  /** Redraw on the next frame. */
  invalidate(): void;
  setBackground(color: ColorRepresentation): void;
  dispose(): void;
}

interface View {
  options: PreviewOptions;
  sensor: SensorView;
  linear: WebGLRenderTarget;
  ctx: CanvasRenderingContext2D | null;
  background: Color;
  inView: boolean;
  observer: IntersectionObserver | null;
  /** What it last drew: sample, scene signature, lighting version. */
  drawn: [number, number, number] | null;
  /** When it last drew (for fairness when the budget runs out). */
  at: number;
}

const VERTEX = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = uv;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}`;

const FRAGMENT = /* glsl */ `
uniform sampler2D linearImage;
varying vec2 vUv;
void main() {
  gl_FragColor = vec4(texture2D(linearImage, vUv).rgb, 1.0);
  #include <tonemapping_fragment>
  #include <colorspace_fragment>
}`;

/** Milliseconds of drawing per animation frame before the rest wait for the next. */
const FRAME_BUDGET_MS = 12;

const materialIds = new WeakMap<Material, number>();
let nextMaterialId = 1;
/** A number for each material, for {@link sceneSignature}. */
function materialId(m: Material): number {
  let id = materialIds.get(m);
  if (id === undefined) materialIds.set(m, (id = nextMaterialId++));
  return id;
}

/**
 * Whether drawing `m` changes its version: three.js draws a transparent double-sided material in
 * two passes and marks it changed for each, so its version counts frames, not changes.
 */
function countsFrames(m: Material): boolean {
  return m.transparent && m.side === DoubleSide && !m.forceSinglePass;
}

/**
 * A cheap fingerprint of what a scene draws: its objects, their geometries and materials (and
 * their versions), its lights' strengths. A mesh loaded, a material changed or a light edited
 * changes it; a pose set by the playhead does not (the sample is checked on its own).
 */
export function sceneSignature(root: Object3D): number {
  let h = 17;
  const mix = (v: number) => {
    h = (Math.imul(h, 31) + (v | 0)) | 0;
  };
  root.traverse((o) => {
    mix(o.id);
    mix(o.visible ? 1 : 0);
    if (o instanceof Mesh) {
      const mesh = o as Mesh<BufferGeometry, Material | Material[]>;
      mix(mesh.geometry.id);
      const m = mesh.material;
      for (const x of Array.isArray(m) ? m : [m]) {
        mix(materialId(x));
        if (!countsFrames(x)) mix(x.version);
      }
    } else if (o instanceof Light) {
      mix(Math.round(o.intensity * 1e6));
      mix(o.color.getHex());
    }
  });
  return h;
}

class SharedPreviews {
  #renderer: WebGLRenderer | null = null;
  #tonemap: { scene: Scene; camera: OrthographicCamera; material: ShaderMaterial } | null = null;
  readonly #views = new Set<View>();
  #raf = 0;
  #version = 0;
  #stopLighting: (() => void) | null = null;

  /** How many previews are registered (for tests and diagnostics). */
  get size(): number {
    return this.#views.size;
  }

  register(options: PreviewOptions): PreviewHandle {
    const view: View = {
      options,
      sensor: new SensorView({ canonical: options.canonical, lut: options.lut, precision: "half" }),
      linear: new WebGLRenderTarget(options.lut.width, options.lut.height, { type: HalfFloatType }),
      ctx: options.canvas.getContext("2d"),
      background: new Color(options.background),
      inView: true,
      observer: null,
      drawn: null,
      at: 0,
    };
    view.sensor.setBackground(view.background);
    if (typeof IntersectionObserver !== "undefined") {
      view.observer = new IntersectionObserver((entries) => {
        const was = view.inView;
        view.inView = entries.at(-1)?.isIntersecting ?? view.inView;
        if (view.inView && !was) this.#wake();
      });
      view.observer.observe(options.canvas);
    }
    this.#views.add(view);
    this.#stopLighting ??= lighting.subscribe(() => {
      this.#version++;
      this.#wake();
    });
    this.#wake();
    return {
      invalidate: () => {
        view.drawn = null;
        this.#wake();
      },
      setBackground: (color) => {
        view.background.set(color);
        view.sensor.setBackground(view.background);
        view.drawn = null;
        this.#wake();
      },
      dispose: () => {
        this.#views.delete(view);
        view.observer?.disconnect();
        view.sensor.dispose();
        view.linear.dispose();
        if (this.#views.size === 0) this.#release();
      },
    };
  }

  /** Redraw every preview (after a change to the scene the signature cannot see). */
  invalidateAll(): void {
    this.#version++;
    this.#wake();
  }

  #wake(): void {
    if (this.#raf === 0 && this.#views.size > 0 && typeof requestAnimationFrame !== "undefined") {
      this.#raf = requestAnimationFrame(this.#tick);
    }
  }

  readonly #tick = (): void => {
    this.#raf = 0;
    if (this.#views.size === 0) return;
    // Keep polling the playheads while any preview is on screen.
    const visible = document.visibilityState !== "hidden";
    if (visible) this.#raf = requestAnimationFrame(this.#tick);
    else return;
    const start = performance.now();
    const signatures = new Map<FrameTreeRuntime, number>();
    const due: View[] = [];
    for (const view of this.#views) {
      if (!view.inView) continue;
      const { runtime, playhead } = view.options;
      let sig = signatures.get(runtime);
      if (sig === undefined) {
        sig = sceneSignature(runtime.root.parent ?? runtime.root);
        signatures.set(runtime, sig);
      }
      const k = playhead.get();
      const d = view.drawn;
      if (d && d[0] === k && d[1] === sig && d[2] === this.#version) continue;
      due.push(view);
    }
    due.sort((a, b) => a.at - b.at);
    for (const view of due) {
      if (performance.now() - start > FRAME_BUDGET_MS) break;
      this.#draw(view, signatures.get(view.options.runtime)!);
    }
  };

  #ensureRenderer(): WebGLRenderer | null {
    if (this.#renderer) return this.#renderer;
    try {
      const canvas = document.createElement("canvas");
      const renderer = new WebGLRenderer({ canvas, antialias: false, alpha: false });
      renderer.setPixelRatio(1);
      renderer.shadowMap.enabled = false;
      canvas.addEventListener("webglcontextlost", () => {
        // A new context on the next frame; every view uploads again.
        if (this.#renderer === renderer) this.#renderer = null;
        for (const v of this.#views) v.drawn = null;
      });
      this.#renderer = renderer;
    } catch {
      return null;
    }
    if (!this.#tonemap) {
      const material = new ShaderMaterial({
        vertexShader: VERTEX,
        fragmentShader: FRAGMENT,
        uniforms: { linearImage: { value: null } },
        depthTest: false,
        depthWrite: false,
      });
      const quad = new Mesh(new PlaneGeometry(2, 2), material);
      quad.frustumCulled = false;
      const scene = new Scene();
      scene.add(quad);
      this.#tonemap = { scene, camera: new OrthographicCamera(-1, 1, 1, -1, 0, 1), material };
    }
    return this.#renderer;
  }

  #draw(view: View, signature: number): void {
    const renderer = this.#ensureRenderer();
    const tonemap = this.#tonemap;
    if (!renderer || !tonemap || !view.ctx) return;
    const { runtime, frame, playhead, lut } = view.options;
    const k = playhead.get();
    runtime.apply(k);
    const scene = runtime.root.parent ?? runtime.root;
    scene.updateMatrixWorld();
    runBeforeDraw(runtime, frame);
    const camera = runtime.frame(frame);
    if (!camera) return;
    const state = lighting.get();
    const size = renderer.getSize(SIZE);
    if (size.x !== lut.width || size.y !== lut.height) renderer.setSize(lut.width, lut.height, false);

    // What the camera sees is the cell's light: no viewer backdrop, fog or room reflections in its image.
    const host = scene instanceof Scene ? scene : null;
    const saved = host ? { background: host.background, fog: host.fog, environment: host.environment } : null;
    if (host) {
      host.background = null;
      host.fog = null;
      host.environment = null;
    }
    renderer.setClearColor(view.background);
    renderer.toneMapping = NeutralToneMapping;
    renderer.toneMappingExposure = exposureOf(state);
    // The physical materials first: a laser frame dims the station's as the camera records them.
    const redress = physicalForPreview(scene);
    const unscale = scaleForPreview(stationScale(state));
    try {
      view.sensor.render(renderer, scene, camera.matrixWorld, view.linear);
      tonemap.material.uniforms.linearImage!.value = view.linear.texture;
      renderer.setRenderTarget(null);
      renderer.render(tonemap.scene, tonemap.camera);
      view.ctx.drawImage(renderer.domElement, 0, 0);
    } finally {
      unscale();
      redress();
      if (host && saved) {
        host.background = saved.background;
        host.fog = saved.fog;
        host.environment = saved.environment;
      }
    }
    view.drawn = [k, signature, this.#version];
    view.at = performance.now();
  }

  #release(): void {
    cancelAnimationFrame(this.#raf);
    this.#raf = 0;
    this.#stopLighting?.();
    this.#stopLighting = null;
    if (this.#tonemap) {
      this.#tonemap.material.dispose();
      (this.#tonemap.scene.children[0] as Mesh).geometry.dispose();
      this.#tonemap = null;
    }
    if (this.#renderer) {
      this.#renderer.dispose();
      this.#renderer.forceContextLoss();
      this.#renderer = null;
    }
  }
}

const SIZE = new Vector2();

/** The studio's previews: one renderer for every camera image. */
export const previews = new SharedPreviews();
