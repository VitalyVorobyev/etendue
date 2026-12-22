/** The prediction camera by camera at one capture, the playhead's: markers found and the levels around them. */

import type { Score } from "./predict";
import { percent } from "../units";

const HEAD = ["camera", "found", "white", "black", "veil", "blur"];

/** `capture` is the capture's index in the scenario; its rows are the cameras that see the target there. */
export function ViewTable({ score, capture }: { score: Score; capture: number }) {
  const rows = score.by_view.filter((v) => v.capture === capture);
  if (rows.length === 0) return <p className="text-[11px] text-fg-muted">No camera sees the target at this capture.</p>;
  return (
    <table className="w-full text-[11px] tabular-nums" data-testid="predicted-views">
      <thead className="text-fg-muted">
        <tr>
          {HEAD.map((h, i) => (
            <th key={h} className={i === 0 ? "text-left font-normal" : "text-right font-normal"}>
              {h}
            </th>
          ))}
        </tr>
      </thead>
      <tbody className="font-mono">
        {rows.map((v) => (
          <tr key={v.camera}>
            <td className="max-w-24 truncate">{score.cameras[v.camera]?.id}</td>
            <td className="text-right" title={`${v.found.toFixed(1)} of ${v.whole} markers wholly in view`}>
              {v.whole > 0 ? percent(v.found / v.whole, 0) : "—"}
            </td>
            <td className="text-right">{v.white_dn.toFixed(0)}</td>
            <td className="text-right">{v.black_dn.toFixed(0)}</td>
            <td className="text-right">{v.veil_dn.toFixed(0)}</td>
            <td className="text-right">{v.blur_px.toFixed(1)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
