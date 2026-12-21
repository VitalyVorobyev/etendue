/**
 * Every camera's preview of a scene, drawn by the studio's shared preview renderer
 * (`preview/sharedPreviews.ts`) exactly as the camera wall draws it, for present mode's capture
 * scripts: a check that a change to the 3-D view leaves what the cameras see as it was.
 */

import type { FrameTreeRuntime } from "@vitavision/three";

import type { Baked } from "../kernel/etendue";
import { previews } from "../preview/sharedPreviews";

/** The camera wall's pixel-centre convention (`panels/CameraView.tsx`). */
const PIXEL_CENTRE = "integer";

const frames = (n: number) =>
  new Promise<void>((resolve) => {
    let left = n;
    const step = () => (--left <= 0 ? resolve() : requestAnimationFrame(step));
    requestAnimationFrame(step);
  });

/** Draw each camera of `current` at `playhead`'s sample; its image as a PNG data URL, by camera id. */
export async function capturePreviews(
  current: Baked,
  runtime: FrameTreeRuntime,
  playhead: { get(): number },
): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  for (const camera of current.loaded.scene.cameras ?? []) {
    const { canonical, lut } = current.session.remap(camera.id, { supersample: 1 }, PIXEL_CENTRE);
    const canvas = document.createElement("canvas");
    canvas.width = camera.resolution[0];
    canvas.height = camera.resolution[1];
    // On the page and in view (a preview off screen is not drawn), but not seen.
    Object.assign(canvas.style, { position: "fixed", left: "0", top: "0", width: "1px", height: "1px", opacity: "0" });
    canvas.style.pointerEvents = "none";
    document.body.append(canvas);
    const handle = previews.register({
      runtime,
      frame: camera.id,
      canonical: {
        width: canonical.resolution[0],
        height: canonical.resolution[1],
        focalPx: canonical.params.intrinsics.fx,
      },
      lut: { width: camera.resolution[0], height: camera.resolution[1], data: lut, pixelCentre: PIXEL_CENTRE },
      playhead,
      canvas,
      background: "black",
    });
    try {
      // One preview a frame at most (the renderer's budget); a few more for good measure.
      await frames(6);
      out[camera.id] = canvas.toDataURL("image/png");
    } finally {
      handle.dispose();
      canvas.remove();
    }
  }
  return out;
}
