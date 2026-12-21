import { describe, expect, it } from "vitest";

import { linkAxes, parseJoints, rotateRpy, toolAxis } from "./urdfAxes";

const URDF = `<robot name="two">
  <link name="base"/><link name="arm"/><link name="wrist"/><link name="tool0"/>
  <joint name="j1" type="revolute">
    <parent link="base"/><child link="arm"/>
    <origin xyz="0 0 0.15" rpy="0 0 0"/><axis xyz="0 0 1"/>
  </joint>
  <joint name="j2" type="revolute">
    <parent link="arm"/><child link="wrist"/>
    <origin xyz="0.4 0 0" rpy="1.5707963267948966 0 0"/><axis xyz="0 0 1"/>
  </joint>
  <joint name="flange" type="fixed">
    <parent link="wrist"/><child link="tool0"/>
    <origin xyz="0 0 0.1" rpy="0 0 0"/>
  </joint>
</robot>`;

describe("the URDF's joint axes", () => {
  it("reads every joint, with its origin and axis", () => {
    const joints = parseJoints(URDF);
    expect(joints.map((j) => j.name)).toEqual(["j1", "j2", "flange"]);
    expect(joints[1]!.xyz).toEqual([0.4, 0, 0]);
    expect(joints[1]!.parent).toBe("arm");
    expect(joints[2]!.type).toBe("fixed");
  });

  it("turns by roll, pitch and yaw as URDF does (Rz·Ry·Rx)", () => {
    const v = rotateRpy([Math.PI / 2, 0, 0], [0, 0, 1]);
    expect(v[1]).toBeCloseTo(-1, 12);
    const w = rotateRpy([0, 0, Math.PI / 2], [1, 0, 0]);
    expect(w[1]).toBeCloseTo(1, 12);
  });

  it("gives a link its own axis and its children's, in its frame", () => {
    const joints = parseJoints(URDF);
    const axes = linkAxes(joints, "arm");
    expect(axes).toHaveLength(2);
    expect(axes[0]!.origin).toEqual([0, 0, 0]);
    expect(axes[0]!.dir).toEqual([0, 0, 1]);
    // j2's axis, z turned by roll π/2: −y in the arm's frame, through (0.4, 0, 0).
    expect(axes[1]!.origin).toEqual([0.4, 0, 0]);
    expect(axes[1]!.dir[1]).toBeCloseTo(-1, 12);
  });

  it("finds the tool's axis through the fixed joints to the TCP", () => {
    const tool = toolAxis(parseJoints(URDF), "wrist", "tool0");
    expect(tool!.dir).toEqual([0, 0, 1]);
    expect(toolAxis(parseJoints(URDF), "base", "tool0")).toBeNull();
  });
});
