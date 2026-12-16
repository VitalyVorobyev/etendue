import type { CanonicalPinhole, FrameTreeRuntime, RemapTable } from "@vitavision/three";
import { useSceneColors } from "@vitavision/three-react";
import { useEffect, useRef } from "react";

import { useLighting } from "../lighting/store";
import { type PreviewHandle, type SampleSource, previews } from "./sharedPreviews";

/** Where a camera sees nothing in a physical image: no light. */
const DARK = "black";

/**
 * A calibrated camera's live image of the scene (the props of `@vitavision/three-react`'s
 * `SensorImage`), drawn by the studio's shared preview renderer (`sharedPreviews.ts`) into a
 * 2-D canvas of the camera's resolution: any number of them cost one WebGL context.
 */
export function LiveSensorImage({
  runtime,
  frame,
  canonical,
  lut,
  playhead,
  className,
  label,
}: {
  runtime: FrameTreeRuntime;
  frame: string;
  canonical: CanonicalPinhole;
  lut: RemapTable;
  playhead: SampleSource;
  className?: string;
  label?: string;
}) {
  const hostRef = useRef<HTMLSpanElement>(null);
  const handleRef = useRef<PreviewHandle | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const { mode } = useLighting();
  const colors = useSceneColors();
  const background = mode === "physical" ? DARK : colors.canvas;
  const name = label ?? `${frame} sensor image`;
  // Read when the preview is made; later changes go through the handle.
  const latest = useRef({ playhead, background, className, name });
  useEffect(() => {
    latest.current = { playhead, background, className, name };
  });
  const canonicalKey = JSON.stringify([canonical.width, canonical.height, canonical.focalPx]);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const canvas = document.createElement("canvas");
    canvas.width = lut.width;
    canvas.height = lut.height;
    canvas.setAttribute("role", "img");
    canvas.className = latest.current.className ?? "";
    canvas.setAttribute("aria-label", latest.current.name);
    host.append(canvas);
    canvasRef.current = canvas;
    const [width, height, focalPx] = JSON.parse(canonicalKey) as [number, number, number];
    const handle = previews.register({
      runtime,
      frame,
      canonical: { width, height, focalPx },
      lut,
      // Through the ref, so a new playhead object never re-registers the preview.
      playhead: { get: () => latest.current.playhead.get() },
      canvas,
      background: latest.current.background,
    });
    handleRef.current = handle;
    return () => {
      handle.dispose();
      handleRef.current = null;
      canvasRef.current = null;
      canvas.remove();
    };
  }, [runtime, frame, canonicalKey, lut]);

  useEffect(() => {
    handleRef.current?.setBackground(background);
  }, [background]);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    canvas.className = className ?? "";
    canvas.setAttribute("aria-label", name);
  }, [className, name]);

  // `display: contents` keeps the layout the canvas's own, as if it were rendered here.
  return <span ref={hostRef} style={{ display: "contents" }} />;
}
