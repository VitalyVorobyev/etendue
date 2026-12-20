/**
 * The 3-D view's depth cues laid over its frame in one pass (`ViewOcclusion.tsx`), before AgX:
 *
 * - the ambient occlusion (`GTAOPass`'s denoised map) multiplies the light;
 * - a thin silhouette line darkens a surface where it stands in front of something farther away.
 *   A white robot before a white wall gets the same light as the wall, so its outline is the cue
 *   that is left. Drawn on the near side of a depth step, from the depth the occlusion rendered
 *   (opaque surfaces only, `occluders.ts`), one of its pixels wide.
 */

import { type Camera, type DepthTexture, type Texture, Vector2 } from "three";
import { ShaderPass } from "three/examples/jsm/postprocessing/ShaderPass.js";

const SHADER = {
  uniforms: {
    tDiffuse: { value: null },
    tOcclusion: { value: null },
    tDepth: { value: null },
    resolution: { value: new Vector2(1, 1) },
    cameraNear: { value: 0.01 },
    cameraFar: { value: 100 },
    occlusion: { value: 1 },
    silhouette: { value: 0.5 },
    step: { value: 0.04 },
  },
  vertexShader: /* glsl */ `
    varying vec2 vUv;
    void main() {
      vUv = uv;
      gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
    }`,
  fragmentShader: /* glsl */ `
    #include <packing>
    uniform sampler2D tDiffuse;
    uniform sampler2D tOcclusion;
    uniform sampler2D tDepth;
    uniform vec2 resolution;
    uniform float cameraNear;
    uniform float cameraFar;
    uniform float occlusion;
    uniform float silhouette;
    uniform float step;
    varying vec2 vUv;

    // Distance along the view axis; the far plane where nothing was drawn.
    float distanceAt(vec2 uv) {
      return -perspectiveDepthToViewZ(texture2D(tDepth, uv).x, cameraNear, cameraFar);
    }

    void main() {
      vec4 color = texture2D(tDiffuse, vUv);
      float ao = mix(1.0, texture2D(tOcclusion, vUv).r, occlusion);
      float z = distanceAt(vUv);
      vec2 px = 1.0 / resolution;
      float far = max(
        max(distanceAt(vUv + vec2(px.x, 0.0)), distanceAt(vUv - vec2(px.x, 0.0))),
        max(distanceAt(vUv + vec2(0.0, px.y)), distanceAt(vUv - vec2(0.0, px.y)))
      ) - z;
      // A step of a few per cent of the distance or more: a silhouette, not a slope.
      float edge = smoothstep(step, 3.0 * step, far / z);
      gl_FragColor = vec4(color.rgb * ao * (1.0 - silhouette * edge), color.a);
    }`,
};

/** The occlusion map and silhouette line over the frame, as `camera` sees `depth`. */
export class OcclusionComposite extends ShaderPass {
  readonly #camera: Camera & { near?: number; far?: number };

  constructor(map: Texture, depth: DepthTexture, camera: Camera, occlusion: number, silhouette: number) {
    super(SHADER);
    this.#camera = camera;
    this.uniforms["tOcclusion"]!.value = map;
    this.uniforms["tDepth"]!.value = depth;
    this.uniforms["occlusion"]!.value = occlusion;
    this.uniforms["silhouette"]!.value = silhouette;
  }

  /** The size of the occlusion's buffers (its depth's): the line is one of their pixels wide. */
  setDepthSize(width: number, height: number): void {
    (this.uniforms["resolution"]!.value as Vector2).set(width, height);
  }

  override render(...args: Parameters<ShaderPass["render"]>): void {
    this.uniforms["cameraNear"]!.value = this.#camera.near ?? 0.01;
    this.uniforms["cameraFar"]!.value = this.#camera.far ?? 100;
    super.render(...args);
  }
}
