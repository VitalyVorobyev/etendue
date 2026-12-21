/**
 * Ambient occlusion in the 3-D view: a display aid that shades creases, joints, contact with the
 * floor and objects close to a wall. In a white cell lit mostly by its walls (`wallsProbe.ts`,
 * one smooth probe for the whole cell), the probe reaches a robot's elbow as fully as an open
 * face, so everything draws the same pale grey; how much of the surrounding walls a point sees
 * is exactly the shading the probe cannot give. Screen-space ground-truth AO (three.js's
 * `GTAOPass`) estimates it from the view's depth and normals, and a thin silhouette line
 * separates a surface from what is behind it (`occlusionComposite.ts`).
 *
 * Drawn over the view's frame after the scene renders and before AgX and the exposure
 * (`viewTone.tsx`) map it to the screen. The camera previews render the scene through their own
 * renderer (`preview/sharedPreviews.ts`) and never see it; nothing is added to the scene, and no
 * meter or number reads the view's pixels. Off on software WebGL (`scene/softwareWebGL.ts`).
 */

import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useRef } from "react";
import { type Camera, HalfFloatType, type Scene, type WebGLRenderer, WebGLRenderTarget } from "three";
import { EffectComposer } from "three/examples/jsm/postprocessing/EffectComposer.js";
import { GTAOPass } from "three/examples/jsm/postprocessing/GTAOPass.js";
import { OutputPass } from "three/examples/jsm/postprocessing/OutputPass.js";
import { RenderPass } from "three/examples/jsm/postprocessing/RenderPass.js";

import { sectionPlanes } from "../scene/SectionView";
import { OcclusionComposite } from "./occlusionComposite";
import { hideNonOccluders } from "./occluders";
import { sameKey, viewKey } from "./viewChange";

/**
 * The occlusion's settings, in metres where they are lengths (the cells are about 1 m). A world
 * radius of 0.35 m reaches from a robot's joint to its neighbour, from a stand to the floor
 * around it, from a part to the wall behind; `thickness` 0.15 m keeps an object well in front of
 * a wall from darkening it. A crease or a corner darkens by about a third, an open face not at all.
 */
export const OCCLUSION = {
  radius: 0.35,
  distanceExponent: 1.5,
  thickness: 0.15,
  distanceFallOff: 0.5,
  scale: 1.6,
  /** Taps of a still view (5 directions), and of one moving (3; programs of both are kept). */
  samples: 32,
  movingSamples: 16,
  /** How much of the occlusion is applied. */
  blend: 0.9,
  /** The denoiser's footprint (px) and taps. */
  denoiseRadius: 12,
  denoiseSamples: 24,
  /** How much the silhouette line darkens. */
  silhouette: 0.5,
} as const;

/**
 * GTAO over the meshes that occlude only (`occluders.ts`), its buffers (depth and normals
 * included) at `scale` of the frame's pixels. It draws nothing on the frame: the composite does.
 */
class ViewGTAOPass extends GTAOPass {
  scale = 1;
  /** What the buffers were computed for (`viewChange.ts`); `null` when they are due. */
  #key: Float64Array | null = null;
  /** Whether the buffers hold the still view's quality (`OCCLUSION.samples`). */
  #refined = false;
  /** The section cut the buffers were computed with (`scene/SectionView.tsx`). */
  #section: readonly unknown[] | null = null;

  override setSize(width: number, height: number): void {
    super.setSize(Math.max(1, Math.round(width * this.scale)), Math.max(1, Math.round(height * this.scale)));
    this.#key = null;
  }

  override render(...args: Parameters<GTAOPass["render"]>): void {
    // After the scene's render pass, so the matrices are this frame's.
    const key = viewKey(this.scene, this.camera);
    // A section cut: the depth and normals see only what is left of the cell.
    const section = sectionPlanes();
    this.normalMaterial.clippingPlanes = section;
    const still = sameKey(this.#key, key) && section === this.#section;
    this.#section = section;
    // A still view keeps its buffers, refined once; a moving one is computed at the lighter setting.
    if (still && this.#refined) return;
    this.#key = key;
    this.#refined = still;
    this.updateGtaoMaterial({ samples: still ? OCCLUSION.samples : OCCLUSION.movingSamples });
    // Only the depth and normals pass draws the scene; the rest are full-screen quads.
    const hidden = hideNonOccluders(this.scene);
    try {
      super.render(...args);
    } finally {
      for (const o of hidden) o.visible = true;
    }
  }
}

function makeComposer(gl: WebGLRenderer, scene: Scene, camera: Camera) {
  // Linear half floats. The scene renders with 4× MSAA, as the canvas's own antialiasing; the
  // composite writes the second buffer, which needs none.
  const target = new WebGLRenderTarget(1, 1, { type: HalfFloatType, samples: 4 });
  const composer = new EffectComposer(gl, target);
  composer.renderTarget2.samples = 0;
  composer.addPass(new RenderPass(scene, camera));
  const ao = new ViewGTAOPass(scene, camera);
  ao.updateGtaoMaterial({
    radius: OCCLUSION.radius,
    distanceExponent: OCCLUSION.distanceExponent,
    thickness: OCCLUSION.thickness,
    distanceFallOff: OCCLUSION.distanceFallOff,
    scale: OCCLUSION.scale,
    screenSpaceRadius: false,
  });
  ao.updatePdMaterial({ radius: OCCLUSION.denoiseRadius, samples: OCCLUSION.denoiseSamples, lumaPhi: 5 });
  ao.output = GTAOPass.OUTPUT.Off;
  ao.needsSwap = false;
  composer.addPass(ao);
  const composite = new OcclusionComposite(ao.gtaoMap, ao.depthTexture, camera, OCCLUSION.blend, OCCLUSION.silhouette);
  composer.addPass(composite);
  // AgX and the exposure the renderer holds (`ViewToneMapping`), and the sRGB encoding.
  composer.addPass(new OutputPass());
  return { composer, ao, composite };
}

/** The passes and the frame size they were set to (`width × height` CSS pixels at `dpr`). */
interface Passes extends ReturnType<typeof makeComposer> {
  sized: string;
}

/**
 * Render the view through its depth cues. Mount inside `SceneCanvas`; it takes over the canvas's
 * rendering (a frame callback of priority 1) while mounted.
 */
export function ViewOcclusion() {
  const gl = useThree((s) => s.gl);
  const scene = useThree((s) => s.scene);
  const camera = useThree((s) => s.camera);
  // Made on the first frame and disposed when the canvas's renderer, scene or camera goes, so a
  // remount (StrictMode's included) disposes exactly what it made.
  const passes = useRef<Passes | null>(null);
  useEffect(
    () => () => {
      const made = passes.current;
      passes.current = null;
      if (!made) return;
      made.composer.dispose();
      made.ao.dispose();
      made.composite.dispose();
    },
    [gl, scene, camera],
  );
  useFrame((state, delta) => {
    passes.current ??= { ...makeComposer(gl, scene, camera), sized: "" };
    const p = passes.current;
    const { width, height } = state.size;
    const dpr = state.viewport.dpr;
    const sized = `${width}x${height}@${dpr}`;
    if (p.sized !== sized) {
      p.sized = sized;
      // The occlusion at CSS pixels: on a high-density screen, a quarter of the frame's pixels.
      p.ao.scale = 1 / Math.max(1, dpr);
      p.composer.setPixelRatio(dpr);
      p.composer.setSize(width, height);
      p.composite.setDepthSize(p.ao.width, p.ao.height);
    }
    p.composer.render(delta);
  }, 1);
  return null;
}
