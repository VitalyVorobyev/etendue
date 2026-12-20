/**
 * How the 3-D view maps light to the screen: AgX, the filmic curve Blender renders with by
 * default (the reference render's), under the shared exposure. A white cell's walls and a
 * strip's glow roll off toward white instead of clipping, and the shadows keep their detail, so a
 * dark robot stays legible against bright walls. The camera previews do not use it: they keep the
 * neutral curve, linear up to near the white as a sensor is (`preview/sharedPreviews.ts`).
 *
 * AgX draws a mid grey where a linear curve does but compresses everything above it, so the
 * metered white (`exposure.ts`'s `WHITE_KEY`) would read dim: the view is exposed `VIEW_GAIN`
 * brighter than the previews to put the white back near where they draw it.
 */

import { useThree } from "@react-three/fiber";
import { useEffect } from "react";
import { AgXToneMapping, type WebGLRenderer } from "three";

/** The 3-D view's exposure over the previews' (AgX's white compression undone at the metered white). */
export const VIEW_GAIN = 1.5;

function applyTone(renderer: WebGLRenderer, exposure: number): void {
  renderer.toneMapping = AgXToneMapping;
  renderer.toneMappingExposure = exposure;
}

/**
 * Put AgX and `exposure` on the view's renderer. Mount it inside `SceneCanvas`, whose own tone
 * mapping runs first (its effect is a sibling before the children): give it the same `exposure`,
 * so both run on a change and this one wins.
 */
export function ViewToneMapping({ exposure }: { exposure: number }) {
  const gl = useThree((s) => s.gl);
  const invalidate = useThree((s) => s.invalidate);
  useEffect(() => {
    applyTone(gl, exposure);
    invalidate();
  }, [gl, exposure, invalidate]);
  return null;
}
