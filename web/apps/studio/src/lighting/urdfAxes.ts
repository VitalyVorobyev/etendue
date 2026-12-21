/**
 * A URDF's joints, read just far enough for the 3-D view's robot livery: each link's joint axes in
 * its own frame (the joint that moves it, and those that move its children) and the direction of
 * the tool, for finding end caps and the flange on the link meshes (`lighting/robotLivery.ts`).
 * Display only: the kinematics are `etendue-kinematics`'s.
 */

export type V = [number, number, number];

export interface UrdfJoint {
  name: string;
  type: string;
  parent: string;
  child: string;
  xyz: V;
  rpy: V;
  axis: V;
}

/** A joint axis in a link's frame: the line through `origin` along unit `dir`. */
export interface Axis {
  origin: V;
  dir: V;
}

const attr = (tag: string, name: string) => new RegExp(`${name}\\s*=\\s*"([^"]*)"`).exec(tag)?.[1];

function triple(text: string | undefined, fallback: V): V {
  if (text === undefined) return fallback;
  const v = text.trim().split(/\s+/).map(Number);
  return v.length === 3 && v.every(Number.isFinite) ? [v[0]!, v[1]!, v[2]!] : fallback;
}

/** The joints of `urdf`, in file order. */
export function parseJoints(urdf: string): UrdfJoint[] {
  const joints: UrdfJoint[] = [];
  for (const m of urdf.matchAll(/<joint\b([^>]*)>([\s\S]*?)<\/joint>/g)) {
    const head = m[1]!;
    const body = m[2]!;
    const tag = (name: string) => new RegExp(`<${name}\\b[^>]*>`).exec(body)?.[0] ?? "";
    const origin = tag("origin");
    joints.push({
      name: attr(head, "name") ?? "",
      type: attr(head, "type") ?? "fixed",
      parent: attr(tag("parent"), "link") ?? "",
      child: attr(tag("child"), "link") ?? "",
      xyz: triple(attr(origin, "xyz"), [0, 0, 0]),
      rpy: triple(attr(origin, "rpy"), [0, 0, 0]),
      axis: triple(attr(tag("axis"), "xyz"), [1, 0, 0]),
    });
  }
  return joints;
}

/** The rotation of URDF roll-pitch-yaw `rpy` (Rz(y)·Ry(p)·Rx(r)) applied to `v`. */
export function rotateRpy(rpy: V, v: V): V {
  const [r, p, y] = rpy;
  const [cr, sr, cp, sp, cy, sy] = [Math.cos(r), Math.sin(r), Math.cos(p), Math.sin(p), Math.cos(y), Math.sin(y)];
  // Rx, then Ry, then Rz.
  const x1 = v[0];
  const y1 = cr * v[1] - sr * v[2];
  const z1 = sr * v[1] + cr * v[2];
  const x2 = cp * x1 + sp * z1;
  const z2 = -sp * x1 + cp * z1;
  return [cy * x2 - sy * y1, sy * x2 + cy * y1, z2];
}

const unit = (v: V): V => {
  const n = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / n, v[1] / n, v[2] / n];
};

const moving = (j: UrdfJoint) => j.type === "revolute" || j.type === "continuous";

/** The axes of the joints at `link`, in its frame: the one that moves it, then its children's. */
export function linkAxes(joints: readonly UrdfJoint[], link: string): Axis[] {
  const axes: Axis[] = [];
  for (const j of joints) {
    if (!moving(j)) continue;
    // A link's frame is its joint's frame: its own axis passes through its origin.
    if (j.child === link) axes.push({ origin: [0, 0, 0], dir: unit(j.axis) });
    else if (j.parent === link) axes.push({ origin: j.xyz, dir: unit(rotateRpy(j.rpy, j.axis)) });
  }
  return axes;
}

/**
 * The tool's axis in `link`'s frame when `tcp` hangs off `link` through fixed joints only (the
 * flange link), its origin the tool frame's and its direction the tool's +Z; otherwise null.
 */
export function toolAxis(joints: readonly UrdfJoint[], link: string, tcp: string): Axis | null {
  // Walk up from the TCP through fixed joints.
  const chain: UrdfJoint[] = [];
  let at = tcp;
  for (let guard = 0; guard < 16 && at !== link; guard++) {
    const j = joints.find((x) => x.child === at);
    if (!j || moving(j)) return null;
    chain.unshift(j);
    at = j.parent;
  }
  if (at !== link) return null;
  // Compose the fixed transforms from the link down to the TCP.
  let origin: V = [0, 0, 0];
  let dir: V = [0, 0, 1];
  for (const j of [...chain].reverse()) {
    const o = rotateRpy(j.rpy, origin);
    origin = [o[0] + j.xyz[0], o[1] + j.xyz[1], o[2] + j.xyz[2]];
    dir = rotateRpy(j.rpy, dir);
  }
  return { origin, dir: unit(dir) };
}
