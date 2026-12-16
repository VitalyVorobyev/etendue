import { GIZMO_LAYER, setLayer } from "@vitavision/three";
import { memo, useEffect, useMemo, useRef } from "react";
import * as THREE from "three";
import { RectAreaLightUniformsLib } from "three/examples/jsm/lights/RectAreaLightUniformsLib.js";
import type { SceneSpec } from "@etendue/wasm";

let rectAreaReady = false;
function ensureRectAreaLight(): void {
  if (!rectAreaReady) {
    RectAreaLightUniformsLib.init();
    rectAreaReady = true;
  }
}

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

/** Props passed to `SceneCanvas` in Studio lit mode, matching `vision-guidance`'s `CELL_CANVAS_PROPS`. */
export const STUDIO_CANVAS_PROPS = {
  lighting: "none",
  shadows: "soft",
  environment: "room",
  environmentIntensity: 0.14,
  background: "rgb(125, 130, 135)",
  toneMapping: "neutral",
  exposure: 1.0,
  grid: 0,
} as const;

/** Hardware GPUs use soft VSM shadows; software WebGL (SwiftShader) falls back to `PCFShadowMap`. */
export function studioCanvasProps() {
  return isSoftwareWebGL() ? { ...STUDIO_CANVAS_PROPS, shadows: true } : STUDIO_CANVAS_PROPS;
}

/** Seeded concrete-like noise for the lab floor. */
function useConcreteTexture(): THREE.Texture | null {
  const texture = useMemo(() => {
    if (typeof document === "undefined") return null;
    const n = 256;
    const canvas = document.createElement("canvas");
    canvas.width = n;
    canvas.height = n;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;
    const img = ctx.createImageData(n, n);
    let seed = 0x5eed;
    const rand = () => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed / 4294967296;
    };
    const coarse = Array.from({ length: 17 * 17 }, rand);
    for (let y = 0; y < n; y++) {
      for (let x = 0; x < n; x++) {
        const gx = (x / n) * 16;
        const gy = (y / n) * 16;
        const ix = Math.floor(gx);
        const iy = Math.floor(gy);
        const tx = gx - ix;
        const ty = gy - iy;
        const c = (i: number, j: number) => coarse[(j % 17) * 17 + (i % 17)]!;
        const blot =
          c(ix, iy) * (1 - tx) * (1 - ty) +
          c(ix + 1, iy) * tx * (1 - ty) +
          c(ix, iy + 1) * (1 - tx) * ty +
          c(ix + 1, iy + 1) * tx * ty;
        const v = 148 + 28 * (blot - 0.5) + 20 * (rand() - 0.5);
        const o = (y * n + x) * 4;
        img.data[o] = v;
        img.data[o + 1] = v;
        img.data[o + 2] = v;
        img.data[o + 3] = 255;
      }
    }
    ctx.putImageData(img, 0, 0);
    const t = new THREE.CanvasTexture(canvas);
    t.wrapS = THREE.RepeatWrapping;
    t.wrapT = THREE.RepeatWrapping;
    t.repeat.set(26, 26);
    t.colorSpace = THREE.SRGBColorSpace;
    return t;
  }, []);
  useEffect(() => () => texture?.dispose(), [texture]);
  return texture;
}

/** Subtle dark breadboard grid texture for the optical bench top. */
function useBreadboardTexture(): THREE.Texture | null {
  const texture = useMemo(() => {
    if (typeof document === "undefined") return null;
    const n = 128;
    const canvas = document.createElement("canvas");
    canvas.width = n;
    canvas.height = n;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;
    ctx.fillStyle = "rgb(43, 48, 54)";
    ctx.fillRect(0, 0, n, n);
    ctx.fillStyle = "rgb(24, 27, 31)";
    for (let y = 16; y < n; y += 32) {
      for (let x = 16; x < n; x += 32) {
        ctx.beginPath();
        ctx.arc(x, y, 2.2, 0, Math.PI * 2);
        ctx.fill();
      }
    }
    ctx.strokeStyle = "rgb(52, 58, 66)";
    ctx.lineWidth = 1;
    ctx.strokeRect(0.5, 0.5, n - 1, n - 1);
    const t = new THREE.CanvasTexture(canvas);
    t.wrapS = THREE.RepeatWrapping;
    t.wrapT = THREE.RepeatWrapping;
    t.repeat.set(14, 10);
    t.anisotropy = 8;
    t.colorSpace = THREE.SRGBColorSpace;
    return t;
  }, []);
  useEffect(() => () => texture?.dispose(), [texture]);
  return texture;
}

interface StationMount {
  id: string;
  x: number;
  y: number;
  z: number;
  outerRadius: number;
}

interface RobotBase {
  id: string;
  pos: [number, number, number];
}

interface CellLayout {
  centerX: number;
  centerY: number;
  sizeX: number;
  sizeY: number;
  tableTopZ: number;
  floorZ: number;
  lightZ: number;
  hasRobot: boolean;
  robotBases: RobotBase[];
  stationMounts: StationMount[];
}

function inferCellLayout(scene: SceneSpec): CellLayout {
  const robots = scene.robots ?? [];
  const hasRobot = robots.length > 0;
  const robotBases: RobotBase[] = robots.map((r) => ({ id: r.id, pos: [...r.parent_se3_self.translation] }));

  // Frame the workcell nicely around the robot + cameras/rigs + targets + lights.
  let minX = 0;
  let maxX = 0;
  let minY = 0;
  let maxY = 0;
  let minZ = 0;
  let maxZ = 0.6;
  const include = (t: readonly [number, number, number]) => {
    minX = Math.min(minX, t[0]);
    maxX = Math.max(maxX, t[0]);
    minY = Math.min(minY, t[1]);
    maxY = Math.max(maxY, t[1]);
    minZ = Math.min(minZ, t[2]);
    maxZ = Math.max(maxZ, t[2]);
  };
  for (const r of robots) include(r.parent_se3_self.translation);
  for (const r of scene.rigs ?? []) {
    if (r.parent === "world" || r.parent === "base") include(r.parent_se3_self.translation);
  }
  for (const c of scene.cameras ?? []) {
    if (c.parent === "world" || c.parent === "base") include(c.parent_se3_self.translation);
  }
  for (const t of scene.targets ?? []) {
    if (t.parent === "world" || t.parent === "base") include(t.parent_se3_self.translation);
  }
  const stationMounts: StationMount[] = [];
  for (const l of scene.lights ?? []) {
    if (l.parent === "world" || l.parent === "base") {
      include(l.parent_se3_self.translation);
      if (l.shape.type === "indirect_annular" || l.shape.type === "annulus") {
        const [x, y, z] = l.parent_se3_self.translation;
        stationMounts.push({ id: l.id, x, y, z, outerRadius: l.shape.outer_radius_m });
      }
    }
  }

  const centerX = hasRobot ? Math.max(0.2, 0.5 * (minX + maxX)) : 0.5 * (minX + maxX);
  const centerY = 0.5 * (minY + maxY);
  const sizeX = hasRobot ? Math.max(1.5, maxX - minX + 0.9) : Math.max(1.2, maxX - minX + 0.8);
  const sizeY = hasRobot ? Math.max(1.1, maxY - minY + 0.8) : Math.max(1.0, maxY - minY + 0.8);
  // Keep the optical table cleanly below world-mounted robots and station flanges.
  const minRobotZ = robotBases.length > 0 ? Math.min(...robotBases.map((b) => b.pos[2])) : 0;
  const tableTopZ = hasRobot ? Math.min(-0.008, minZ - 0.008, minRobotZ - 0.008) : Math.min(-0.14, minZ - 0.14);
  const floorZ = tableTopZ - 0.72;
  const lightZ = Math.max(1.65, maxZ + 1.15);

  return { centerX, centerY, sizeX, sizeY, tableTopZ, floorZ, lightZ, hasRobot, robotBases, stationMounts };
}

/**
 * Industrial lab workcell matching `vision-guidance`'s look: overhead soft-box panel,
 * concrete floor with fog, extruded-aluminum optical breadboard bench, and steel robot pedestals.
 * Placed on `GIZMO_LAYER` so simulated camera views (`SensorImage`) stay unaffected.
 */
export const WorkcellEnvironment = memo(function WorkcellEnvironment({ scene }: { scene: SceneSpec }) {
  const concrete = useConcreteTexture();
  const breadboard = useBreadboardTexture();
  const layout = useMemo(() => inferCellLayout(scene), [scene]);
  const groupRef = useRef<THREE.Group>(null);
  const soft = !isSoftwareWebGL();

  const spot = useMemo(() => {
    const s = new THREE.SpotLight(0xfff6ea, 2.6, 0, 0.68, 1.0, 2);
    s.position.set(layout.centerX, layout.centerY, layout.lightZ);
    s.target.position.set(layout.centerX, layout.centerY, layout.tableTopZ);
    s.castShadow = true;
    s.shadow.mapSize.set(soft ? 1024 : 512, soft ? 1024 : 512);
    s.shadow.camera.near = 0.3;
    s.shadow.camera.far = 4.0;
    s.shadow.radius = soft ? 5 : 3;
    s.shadow.blurSamples = soft ? 10 : 4;
    s.shadow.bias = -0.0004;
    return s;
  }, [layout, soft]);
  useEffect(() => () => spot.dispose(), [spot]);

  useEffect(() => {
    if (soft) ensureRectAreaLight();
  }, [soft]);

  // Put static lab props (floor/table/ceiling) on GIZMO_LAYER so CameraView's SensorImage renders
  // only the true optical scene without bench occlusion.
  useEffect(() => {
    if (groupRef.current) setLayer(groupRef.current, GIZMO_LAYER);
  }, [layout]);

  const slab = 0.032;
  const legH = Math.max(0.1, layout.tableTopZ - slab - layout.floorZ);
  const inset = 0.04;
  const profileColor = 0xb8bcc1;
  const panelW = 1.0;
  const panelH = 0.7;
  const ceilingZ = 0.6;

  return (
    <>
      <fog attach="fog" args={[0x7d8287, 5.0, 12.5]} />
      {/* Studio lights stay on default layer 0 so PBR robot & rig materials are properly lit. */}
      {soft ? (
        <rectAreaLight
          position={[layout.centerX, layout.centerY, layout.lightZ - 0.004]}
          args={[0xfff6ea, 2.0, panelW, panelH]}
        />
      ) : (
        <pointLight
          position={[layout.centerX, layout.centerY, layout.lightZ - 0.05]}
          intensity={1.8}
          color={0xfff6ea}
          distance={6}
          decay={2}
        />
      )}
      <primitive object={spot} />
      <primitive object={spot.target} />
      <hemisphereLight args={[0xe8edf2, 0x5a5d60, 0.42]} />
      <directionalLight position={[-1.4, 1.6, 2.2]} intensity={0.45} color={0xdbeafe} />

      <group ref={groupRef}>
        {/* Concrete lab floor */}
        <mesh position={[layout.centerX, layout.centerY, layout.floorZ]} receiveShadow>
          <planeGeometry args={[60, 60]} />
          <meshStandardMaterial color={0xffffff} map={concrete} roughness={0.92} />
        </mesh>

        {/* Overhead studio soft-box housing + ceiling cables */}
        <group position={[layout.centerX, layout.centerY, layout.lightZ]}>
          <mesh position={[0, 0, 0.002]}>
            <planeGeometry args={[panelW, panelH]} />
            <meshStandardMaterial
              color={0xffffff}
              emissive={0xfff6ea}
              emissiveIntensity={2.0}
              side={THREE.DoubleSide}
            />
          </mesh>
          <mesh position={[0, 0, 0.028]}>
            <boxGeometry args={[panelW + 0.04, panelH + 0.04, 0.048]} />
            <meshStandardMaterial color={0xc9ccd0} metalness={0.6} roughness={0.4} />
          </mesh>
          {[-1, 1].flatMap((sx) =>
            [-1, 1].map((sy) => (
              <mesh
                key={`cable-${sx}-${sy}`}
                position={[(sx * panelW) / 2.4, (sy * panelH) / 2.4, ceilingZ / 2]}
                rotation={[Math.PI / 2, 0, 0]}
              >
                <cylinderGeometry args={[0.0018, 0.0018, ceilingZ, 6]} />
                <meshStandardMaterial color={0x2b2f33} metalness={0.8} roughness={0.4} />
              </mesh>
            )),
          )}
        </group>

        {/* Optical breadboard table */}
        <group position={[layout.centerX, layout.centerY, layout.tableTopZ]}>
          <mesh position={[0, 0, -slab / 2]} receiveShadow castShadow>
            <boxGeometry args={[layout.sizeX, layout.sizeY, slab]} />
            <meshStandardMaterial attach="material-0" color={0x26282b} roughness={0.8} />
            <meshStandardMaterial attach="material-1" color={0x26282b} roughness={0.8} />
            <meshStandardMaterial attach="material-2" color={0x26282b} roughness={0.8} />
            <meshStandardMaterial attach="material-3" color={0x26282b} roughness={0.8} />
            <meshStandardMaterial
              attach="material-4"
              color={0xffffff}
              map={breadboard}
              roughness={0.65}
              metalness={0.2}
            />
            <meshStandardMaterial attach="material-5" color={0x26282b} roughness={0.8} />
          </mesh>

          {[-1, 1].flatMap((ix) =>
            [-1, 1].map((iy) => (
              <mesh
                key={`leg-${ix}-${iy}`}
                position={[ix * (layout.sizeX / 2 - inset), iy * (layout.sizeY / 2 - inset), -slab - legH / 2]}
                receiveShadow
              >
                <boxGeometry args={[0.045, 0.045, legH]} />
                <meshStandardMaterial color={profileColor} metalness={0.7} roughness={0.35} />
              </mesh>
            )),
          )}
          {[0, 1].map((axis) =>
            [-1, 1].map((side) => (
              <mesh
                key={`apron-${axis}-${side}`}
                position={
                  axis === 0
                    ? [0, side * (layout.sizeY / 2 - inset), -slab - 0.035]
                    : [side * (layout.sizeX / 2 - inset), 0, -slab - 0.035]
                }
              >
                <boxGeometry
                  args={axis === 0 ? [layout.sizeX - 2 * inset, 0.04, 0.04] : [0.04, layout.sizeY - 2 * inset, 0.04]}
                />
                <meshStandardMaterial color={profileColor} metalness={0.7} roughness={0.35} />
              </mesh>
            )),
          )}
        </group>

        {/* Robot base mounting plates / pedestals */}
        {layout.robotBases.map((base) => {
          const pedH = Math.max(0.012, base.pos[2] - layout.tableTopZ);
          return (
            <group key={`pedestal-${base.id}`} position={[base.pos[0], base.pos[1], layout.tableTopZ]}>
              <mesh position={[0, 0, pedH / 2]} castShadow receiveShadow>
                <boxGeometry args={[0.24, 0.24, pedH]} />
                <meshStandardMaterial color={0x3a3f45} metalness={0.4} roughness={0.5} />
              </mesh>
              <mesh position={[0, 0, pedH - 0.004]} receiveShadow>
                <boxGeometry args={[0.27, 0.27, 0.008]} />
                <meshStandardMaterial color={0x5f656b} metalness={0.65} roughness={0.35} />
              </mesh>
            </group>
          );
        })}

        {/* Riser plinths grounding world-mounted illumination stations onto the optical breadboard */}
        {layout.stationMounts.map((m) => {
          const flangeBottomZ = m.z - 0.008;
          const riserH = flangeBottomZ - layout.tableTopZ;
          if (riserH <= 0.003) return null;
          const r = m.outerRadius + 0.016;
          return (
            <mesh
              key={`station-riser-${m.id}`}
              position={[m.x, m.y, layout.tableTopZ + riserH / 2]}
              rotation={[Math.PI / 2, 0, 0]}
              castShadow
              receiveShadow
            >
              <cylinderGeometry args={[r, r + 0.008, riserH, 48]} />
              <meshStandardMaterial color={0x3a3f45} metalness={0.55} roughness={0.45} />
            </mesh>
          );
        })}
      </group>
    </>
  );
});
