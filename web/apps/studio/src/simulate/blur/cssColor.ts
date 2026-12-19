/** A design token's colour as RGB: the canvas cannot read `var(--color-…)`, so the browser resolves it. */
export function tokenRgb(
  token: string,
  fallback: readonly [number, number, number] = [96, 96, 96],
): [number, number, number] {
  if (typeof document === "undefined") return [...fallback];
  const probe = document.createElement("span");
  probe.style.color = `var(${token})`;
  probe.style.display = "none";
  document.body.append(probe);
  const css = getComputedStyle(probe).color;
  probe.remove();
  const ctx = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
  if (!ctx) return [...fallback];
  ctx.clearRect(0, 0, 1, 1);
  ctx.fillStyle = css;
  ctx.fillRect(0, 0, 1, 1);
  const d = ctx.getImageData(0, 0, 1, 1).data;
  return d[3] === 0 ? [...fallback] : [d[0]!, d[1]!, d[2]!];
}
