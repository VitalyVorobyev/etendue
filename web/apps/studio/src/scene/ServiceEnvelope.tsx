/**
 * The service envelope (`scene/viewAids.ts`): the keep-out about a fixed rig's axis where its
 * sensor head is lifted straight up and out and put back, drawn as a translucent cylinder of the
 * view's radius from under the head's hardware to well above it, open at the top with an arrow
 * for the way it comes out, and a label. In the rig's frame (its axis is the frame's +Z). On the
 * gizmo layer: the camera previews never see it.
 */

import { GIZMO_LAYER } from "@vitavision/three";
import { useFrame } from "@react-three/fiber";
import { useEffect, useMemo } from "react";
import * as THREE from "three";

import { LABEL_HEIGHT, labelTexture } from "./Annotations";

/** How far the envelope reaches below and above the rig's origin (m). */
export const ENVELOPE_BELOW = 0.12;
export const ENVELOPE_ABOVE = 0.4;

const COLOUR = 0x45c4dc;
const onView = (o: THREE.Object3D | null) => {
  o?.layers.set(GIZMO_LAYER);
  if (o) o.userData.noSection = true;
};

/** The envelope's outline: a circle at each end and four uprights. */
function outline(radius: number): THREE.BufferGeometry {
  const points: number[] = [];
  const n = 96;
  for (const z of [-ENVELOPE_BELOW, ENVELOPE_ABOVE]) {
    for (let i = 0; i < n; i++) {
      const a0 = (2 * Math.PI * i) / n;
      const a1 = (2 * Math.PI * (i + 1)) / n;
      points.push(radius * Math.cos(a0), radius * Math.sin(a0), z, radius * Math.cos(a1), radius * Math.sin(a1), z);
    }
  }
  for (let k = 0; k < 4; k++) {
    const a = (Math.PI / 2) * k + Math.PI / 4;
    points.push(
      radius * Math.cos(a),
      radius * Math.sin(a),
      -ENVELOPE_BELOW,
      radius * Math.cos(a),
      radius * Math.sin(a),
      ENVELOPE_ABOVE,
    );
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(points, 3));
  return g;
}

export function ServiceEnvelope({ radius }: { radius: number }) {
  const shell = useMemo(() => {
    const g = new THREE.CylinderGeometry(radius, radius, ENVELOPE_BELOW + ENVELOPE_ABOVE, 96, 1, true);
    g.rotateX(Math.PI / 2);
    g.translate(0, 0, (ENVELOPE_ABOVE - ENVELOPE_BELOW) / 2);
    return g;
  }, [radius]);
  const lines = useMemo(() => outline(radius), [radius]);
  const arrow = useMemo(() => {
    const shaft = new THREE.CylinderGeometry(0.004, 0.004, 0.12, 12);
    shaft.rotateX(Math.PI / 2);
    shaft.translate(0, 0, ENVELOPE_ABOVE + 0.06);
    const head = new THREE.ConeGeometry(0.014, 0.035, 20);
    head.rotateX(Math.PI / 2);
    head.translate(0, 0, ENVELOPE_ABOVE + 0.135);
    return [shaft, head];
  }, []);
  const label = useMemo(() => {
    const { texture, aspect } = labelTexture(
      "Service keep-out",
      `r ${Math.round(radius * 1000)} mm · the head lifts out from above`,
    );
    const s = new THREE.Sprite(new THREE.SpriteMaterial({ map: texture, depthTest: false, sizeAttenuation: false }));
    const h = LABEL_HEIGHT * 1.6;
    s.scale.set(h * aspect, h, 1);
    s.center.set(0, 0);
    s.position.set(radius, 0, ENVELOPE_ABOVE + 0.02);
    s.renderOrder = 999;
    s.raycast = () => {};
    return s;
  }, [radius]);
  // The label keeps its brightness under the view's exposure, as the annotations' do.
  useFrame(({ gl }) => label.material.color.setScalar(1 / (gl.toneMappingExposure > 0 ? gl.toneMappingExposure : 1)));
  useEffect(
    () => () => {
      shell.dispose();
      lines.dispose();
      arrow.forEach((g) => g.dispose());
      label.material.map?.dispose();
      label.material.dispose();
    },
    [shell, lines, arrow, label],
  );
  return (
    <group>
      <mesh ref={onView} geometry={shell} raycast={() => undefined} renderOrder={990}>
        <meshBasicMaterial color={COLOUR} transparent opacity={0.13} depthWrite={false} side={THREE.DoubleSide} />
      </mesh>
      <lineSegments ref={onView} geometry={lines} raycast={() => undefined} renderOrder={991}>
        <lineBasicMaterial color={COLOUR} transparent opacity={0.9} />
      </lineSegments>
      {arrow.map((g, i) => (
        // eslint-disable-next-line react/no-array-index-key
        <mesh key={i} ref={onView} geometry={g} raycast={() => undefined}>
          <meshBasicMaterial color={COLOUR} />
        </mesh>
      ))}
      <primitive ref={onView} object={label} />
    </group>
  );
}
