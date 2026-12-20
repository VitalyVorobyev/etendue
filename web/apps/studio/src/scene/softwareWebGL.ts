/** Whether WebGL runs on the CPU: where `RectAreaLight` and soft shadows are too slow. */

let cachedSoftwareWebGL: boolean | null = null;
/** Detect CPU software WebGL (e.g. SwiftShader on CI) so expensive VSM/RectAreaLight passes can fall back. */
export function isSoftwareWebGL(): boolean {
  if (cachedSoftwareWebGL !== null) return cachedSoftwareWebGL;
  if (typeof document === "undefined") return false;
  try {
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl2") ?? canvas.getContext("webgl");
    if (!gl) {
      cachedSoftwareWebGL = false;
      return false;
    }
    const dbg = gl.getExtension("WEBGL_debug_renderer_info");
    const renderer = String(dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER));
    gl.getExtension("WEBGL_lose_context")?.loseContext();
    cachedSoftwareWebGL = /swiftshader|llvmpipe|softpipe|software/i.test(renderer);
  } catch {
    cachedSoftwareWebGL = false;
  }
  return cachedSoftwareWebGL;
}
