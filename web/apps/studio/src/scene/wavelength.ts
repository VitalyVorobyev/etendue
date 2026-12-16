/**
 * The display colour of monochromatic light: an approximation of the CIE colour of a
 * wavelength (Bruton's piecewise ramps), linear RGB with its largest channel 1. For drawing a
 * laser's sheet and stripe, not for colorimetry.
 */
export function wavelengthColor(nm: number): [number, number, number] {
  let r = 0;
  let g = 0;
  let b = 0;
  if (nm < 440) {
    r = Math.max(0, (440 - nm) / 60);
    b = 1;
  } else if (nm < 490) {
    g = (nm - 440) / 50;
    b = 1;
  } else if (nm < 510) {
    g = 1;
    b = (510 - nm) / 20;
  } else if (nm < 580) {
    r = (nm - 510) / 70;
    g = 1;
  } else if (nm < 645) {
    r = 1;
    g = (645 - nm) / 65;
  } else {
    r = 1;
  }
  const m = Math.max(r, g, b, 1e-9);
  return [r / m, g / m, b / m];
}
