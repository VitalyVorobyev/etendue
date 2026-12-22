/** The playback bar with, in the Cell workspace, the switches of the camera wall and the Motion dock. */

import { Button } from "@vitavision/ui";
import { PlaybackBar, type PlaybackMarker, type Playhead, usePlaybackClock } from "@vitavision/workbench";
import { Activity, Camera } from "lucide-react";
import { type ReactNode, useState } from "react";

import type { Studio } from "../state/studio";

export function PlaybackDock({
  shown,
  studio,
  playhead,
  playing,
  markers,
  cell,
}: {
  /** Whether the bar shows; the clock runs either way. */
  shown: boolean;
  studio: Studio;
  playhead: Playhead;
  playing: boolean;
  markers: PlaybackMarker[];
  /** The Cell workspace's switches; null elsewhere. */
  cell: {
    cameras: boolean;
    motion: boolean;
    onCameras: () => void;
    onMotion: () => void;
    layout: ReactNode;
  } | null;
}) {
  const [speed, setSpeed] = useState(1);
  const [loop, setLoop] = useState(false);
  usePlaybackClock({ playhead, playing, speed, loop, onEnd: () => studio.setPlaying(false) });
  if (!shown) return null;
  return (
    <div className="flex items-center border-t border-line bg-surface">
      <div className="min-w-0 flex-1">
        <PlaybackBar
          playhead={playhead}
          playing={playing}
          onPlayingChange={studio.setPlaying}
          speed={speed}
          onSpeedChange={setSpeed}
          loop={loop}
          onLoopChange={setLoop}
          markers={markers}
        />
      </div>
      {cell && (
        <div className="flex shrink-0 items-center gap-1 pr-2">
          {cell.layout}
          <Button
            size="sm"
            variant={cell.cameras ? "primary" : "ghost"}
            aria-pressed={cell.cameras}
            icon={<Camera className="size-3.5" />}
            onClick={cell.onCameras}
          >
            Camera Views
          </Button>
          <Button
            size="sm"
            variant={cell.motion ? "primary" : "ghost"}
            aria-pressed={cell.motion}
            icon={<Activity className="size-3.5" />}
            onClick={cell.onMotion}
          >
            Motion
          </Button>
        </div>
      )}
    </div>
  );
}
