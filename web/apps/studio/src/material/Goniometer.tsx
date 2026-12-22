/**
 * A surface under one light, in 3-D: the light and the camera on their arc, the mirror direction,
 * and what the surface sends in every direction (the print's light and the mirrored light).
 */

import type { SurfaceReflection } from "@etendue/wasm";
import { SceneCanvas, useSceneColors } from "@vitavision/three-react";
import { useEffect, useMemo } from "react";
import { BufferAttribute, BufferGeometry, Color, DoubleSide, Quaternion, Vector3 } from "three";

import { type MaterialSetting, lobeMesh } from "./geometry";
import { fromDeg } from "../units";

const ARC = 0.24;
type P3 = [number, number, number];

const onArc = (deg: number, r = ARC): P3 => [r * Math.sin(fromDeg(deg)), 0, r * Math.cos(fromDeg(deg))];

/** The coupon under the light: the print's two states, whatever the theme. */
const PAPER = new Color().setRGB(0.8, 0.8, 0.8);
const INK = new Color().setRGB(0.02, 0.02, 0.02);

/** A line through points; every other stretch of it with `dashed`. */
function Path({ points, color, dashed = false }: { points: P3[]; color: string; dashed?: boolean }) {
  const geometry = useMemo(() => {
    const ends = points.slice(1).flatMap((b, i) => (dashed && i % 2 === 1 ? [] : [...points[i]!, ...b]));
    return new BufferGeometry().setAttribute("position", new BufferAttribute(new Float32Array(ends), 3));
  }, [points, dashed]);
  useEffect(() => () => geometry.dispose(), [geometry]);
  return (
    <lineSegments geometry={geometry}>
      <lineBasicMaterial color={color} />
    </lineSegments>
  );
}

/** Points from the surface to `deg` on the arc. */
const spoke = (deg: number): P3[] => Array.from({ length: 24 }, (_, i) => onArc(deg, (ARC * i) / 23));

function Lobe({ lobes, of, colour }: { lobes: SurfaceReflection["lobes"]; of: "white" | "mirrored"; colour: string }) {
  const geometry = useMemo(() => {
    const { positions, indices } = lobeMesh(lobes.polar_rad, lobes.azimuth_rad, lobes[of]);
    const g = new BufferGeometry();
    g.setAttribute("position", new BufferAttribute(positions, 3));
    g.setIndex(indices);
    g.computeVertexNormals();
    return g;
  }, [lobes, of]);
  useEffect(() => () => geometry.dispose(), [geometry]);
  return (
    <mesh geometry={geometry} position={[0, 0, 0.002]}>
      <meshStandardMaterial color={colour} transparent opacity={0.55} side={DoubleSide} depthWrite={false} />
    </mesh>
  );
}

/** A film across a ray: a disc with a bar along its axis. */
function FilmDisc({ at, angle, colour }: { at: number; angle: number; colour: string }) {
  const { quaternion, position } = useMemo(() => {
    const to = new Vector3(...onArc(at, 1));
    // As the kernel lays a film: from across the plane of incidence, turned about the ray.
    const across = new Vector3(0, 1, 0);
    const inPlane = across.clone().cross(to);
    const axis = across.multiplyScalar(Math.cos(fromDeg(angle))).addScaledVector(inPlane, Math.sin(fromDeg(angle)));
    const q = new Quaternion().setFromUnitVectors(new Vector3(0, 0, 1), to);
    const bar = new Vector3(1, 0, 0).applyQuaternion(q);
    const turn = new Quaternion().setFromUnitVectors(bar, axis);
    return { quaternion: turn.multiply(q), position: onArc(at, ARC * 0.8) };
  }, [at, angle]);
  return (
    <group position={position} quaternion={quaternion}>
      <mesh>
        <circleGeometry args={[0.022, 40]} />
        <meshStandardMaterial color={colour} transparent opacity={0.4} side={DoubleSide} depthWrite={false} />
      </mesh>
      <mesh>
        <boxGeometry args={[0.044, 0.003, 0.002]} />
        <meshStandardMaterial color={colour} />
      </mesh>
    </group>
  );
}

function Body({ at, colour }: { at: number; colour: string }) {
  const points = useMemo(() => spoke(at), [at]);
  return (
    <>
      <mesh position={onArc(at)}>
        <sphereGeometry args={[0.011, 24, 16]} />
        <meshStandardMaterial color={colour} />
      </mesh>
      <Path points={points} color={colour} />
    </>
  );
}

export function Goniometer({ setting, report }: { setting: MaterialSetting; report: SurfaceReflection }) {
  const arc = useMemo(() => Array.from({ length: 35 }, (_, i) => onArc(-85 + 5 * i)), []);
  const mirror = useMemo(() => spoke(-setting.light), [setting.light]);
  const colours = useSceneColors();
  return (
    <SceneCanvas
      className="h-full w-full"
      label="The surface under the light, with what it sends in each direction"
      up={[0, 0, 1]}
      eye={[0.12, -0.44, 0.24]}
      target={[0, 0, 0.09]}
    >
      <ambientLight intensity={0.9} />
      <directionalLight position={[0.5, -1, 1.5]} intensity={1.4} />
      <mesh position={[-0.03, 0, -0.001]}>
        <boxGeometry args={[0.06, 0.12, 0.002]} />
        <meshStandardMaterial color={PAPER} />
      </mesh>
      <mesh position={[0.03, 0, -0.001]}>
        <boxGeometry args={[0.06, 0.12, 0.002]} />
        <meshStandardMaterial color={INK} />
      </mesh>
      <Path points={arc} color={colours.muted} />
      <Path points={mirror} color={colours.defect} dashed />
      <Lobe lobes={report.lobes} of="white" colour={colours.signal} />
      <Lobe lobes={report.lobes} of="mirrored" colour={colours.defect} />
      <Body at={setting.light} colour={colours.warn} />
      <Body at={setting.view} colour={colours.normal} />
      {setting.lightFilm.on && <FilmDisc at={setting.light} angle={setting.lightFilm.angle} colour={colours.warn} />}
      {setting.cameraFilm.on && <FilmDisc at={setting.view} angle={setting.cameraFilm.angle} colour={colours.normal} />}
    </SceneCanvas>
  );
}
