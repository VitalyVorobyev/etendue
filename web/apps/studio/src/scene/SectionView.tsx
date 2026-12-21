/**
 * The section view (`scene/viewAids.ts`): the cell cut by a vertical plane through the rig's axis,
 * the half toward the eye taken away as the eye moves round, so the inside of a light table, an
 * enclosure and a sensor mount shows. Cut surfaces are closed in a flat dark grey: each mesh gets
 * a twin of its back faces behind it, which shows only where the cut opened its front.
 *
 * Only the view's renderer clips (local clipping is on for it alone); a camera preview's renderer
 * ignores the planes, and the twins are on the gizmo layer, so the previews draw the whole cell.
 * Meshes marked `userData.noSection` (the backdrop, the view's overlays, the robot, whose arm
 * crosses the cut) are never cut. What is cut away casts no shadow, and the view's ambient
 * occlusion (`lighting/ViewOcclusion.tsx`) reads its depth and normals through the same cut
 * (`sectionPlanes`).
 */

import { GIZMO_LAYER } from "@vitavision/three";
import { useFrame, useThree } from "@react-three/fiber";
import { useEffect, useRef } from "react";
import * as THREE from "three";

/** The cut in force, if any: the view's occlusion pass clips its normals with it. */
let active: THREE.Plane[] | null = null;

/** The planes the view is cut by, or `null` when it is whole. */
export function sectionPlanes(): THREE.Plane[] | null {
  return active;
}

/** How often (frames) the cut looks for meshes that arrived since. */
const REFRESH = 30;

/** Turn `renderer`'s local clipping on or off; returns what it was. */
function localClipping(renderer: THREE.WebGLRenderer, on: boolean): boolean {
  const was = renderer.localClippingEnabled;
  renderer.localClippingEnabled = on;
  return was;
}

export function SectionView({ axis }: { axis: [number, number] }) {
  const { gl, scene } = useThree();
  const plane = useRef(new THREE.Plane(new THREE.Vector3(1, 0, 0), 0));
  const refresh = useRef<() => void>(() => {});
  const frame = useRef(0);

  useEffect(() => {
    const cutPlane = plane.current;
    const cut = new Map<THREE.Material, { planes: THREE.Plane[] | null; shadows: boolean }>();
    const caps: THREE.Mesh[] = [];
    const cap = new THREE.MeshBasicMaterial({
      color: 0x3a3e44,
      side: THREE.BackSide,
      clippingPlanes: [cutPlane],
      polygonOffset: true,
      polygonOffsetFactor: 1,
      polygonOffsetUnits: 1,
    });
    const apply = () => {
      scene.traverse((o) => {
        const mesh = o as THREE.Mesh;
        if (!mesh.isMesh || mesh.userData.noSection || mesh.userData.sectionCap) return;
        for (const m of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
          if (cut.has(m)) continue;
          cut.set(m, { planes: m.clippingPlanes, shadows: m.clipShadows });
          m.clippingPlanes = [cutPlane];
          m.clipShadows = true;
          m.needsUpdate = true;
        }
        if (!mesh.userData.sectionCapped) {
          mesh.userData.sectionCapped = true;
          const twin = new THREE.Mesh(mesh.geometry, cap);
          twin.userData.sectionCap = true;
          twin.layers.set(GIZMO_LAYER);
          twin.raycast = () => {};
          mesh.add(twin);
          caps.push(twin);
        }
      });
    };
    refresh.current = apply;
    const was = localClipping(gl, true);
    const planes = [cutPlane];
    active = planes;
    apply();
    return () => {
      refresh.current = () => {};
      if (active === planes) active = null;
      localClipping(gl, was);
      for (const [m, was] of cut) {
        m.clippingPlanes = was.planes;
        m.clipShadows = was.shadows;
        m.needsUpdate = true;
      }
      for (const twin of caps) {
        if (twin.parent) twin.parent.userData.sectionCapped = false;
        twin.removeFromParent();
      }
      cap.dispose();
    };
  }, [gl, scene]);

  useFrame(({ camera }) => {
    if (frame.current++ % REFRESH === 0) refresh.current();
    // The plane through the axis facing away from the eye: the near half is cut away.
    const away = new THREE.Vector3(axis[0] - camera.position.x, axis[1] - camera.position.y, 0);
    if (away.lengthSq() < 1e-9) away.set(0, 1, 0);
    plane.current.setFromNormalAndCoplanarPoint(away.normalize(), new THREE.Vector3(axis[0], axis[1], 0));
  });
  return null;
}
