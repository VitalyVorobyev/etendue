/**
 * The Light workspace (ADR 0014, step 1): calib-light's own pages, served by the
 * `calib-light-server` the shell starts, in a frame filling the workspace and opened on its
 * Station tab. Above it, the server's state (not found, wrong version, starting, running), the
 * settings that find it, and the hand-off *use this design*. The frame is a stopgap: calib-light's
 * views move into the studio in step 2, and until then they keep their own look.
 *
 * In a browser the workspace exists only when a server is given (`VITE_CALIB_LIGHT_URL`); there
 * it frames that server and nothing else.
 */

import { Button, Callout, Disclosure, Empty, StatusDot } from "@vitavision/ui";
import { FolderOpen, Play, RotateCw, Square } from "lucide-react";
import { useEffect } from "react";

import { isTauri } from "../io/tauri";
import { PathInput } from "../simulate/panel/controls";
import { type ServerStatus, frameUrl } from "./calibLight";
import { ImportStation } from "./ImportStation";
import {
  BROWSER_SERVER,
  pickSetting,
  refreshServer,
  serverUrl,
  setSettings,
  startServer,
  stopServer,
  useLight,
} from "./store";

/** The server's state in a few words, as a dot. */
function StateDot({ status, busy }: { status: ServerStatus | null; busy: string | null }) {
  if (busy === "starting" || status?.state === "starting") return <StatusDot tone="info">starting…</StatusDot>;
  if (status === null) return <StatusDot tone="neutral">checking…</StatusDot>;
  switch (status.state) {
    case "running":
      return <StatusDot tone="normal">running {status.version}</StatusDot>;
    case "stopped":
      return <StatusDot tone="neutral">found {status.version}, not running</StatusDot>;
    case "wrong_version":
      return (
        <StatusDot tone="warning">
          version {status.version} (the studio speaks to {status.range})
        </StatusDot>
      );
    case "not_found":
      return <StatusDot tone="defect">not found</StatusDot>;
    case "failed":
      return <StatusDot tone="defect">stopped</StatusDot>;
  }
}

/** Where the server is found: its executable and, for a build without them, its pages. */
function Settings({ exe, pages }: { exe: string; pages: string }) {
  return (
    <div className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-1.5 text-[11px]">
      <span className="text-fg-muted">Server</span>
      <PathInput
        aria-label="calib-light-server executable"
        placeholder="calib-light-server ($ETENDUE_CALIB_LIGHT, PATH, ~/.cargo/bin)"
        value={exe}
        onChange={(e) => setSettings({ exe: e.target.value })}
        onBlur={() => void refreshServer()}
      />
      <Button
        size="sm"
        variant="ghost"
        icon={<FolderOpen className="size-3.5" />}
        onClick={() => void pickSetting(false)}
      >
        Choose…
      </Button>
      <span className="text-fg-muted">Pages</span>
      <PathInput
        aria-label="calib-light pages folder"
        placeholder="its own (a build with embed-web), or calib-light's web/dist"
        value={pages}
        onChange={(e) => setSettings({ pages: e.target.value })}
        onBlur={() => void refreshServer()}
      />
      <Button
        size="sm"
        variant="ghost"
        icon={<FolderOpen className="size-3.5" />}
        onClick={() => void pickSetting(true)}
      >
        Choose…
      </Button>
    </div>
  );
}

/** What to say, and offer, for a server that is not running. */
function NotRunning({ status }: { status: ServerStatus | null }) {
  if (status === null || status.state === "starting" || status.state === "running") return null;
  switch (status.state) {
    case "not_found":
      return (
        <Callout tone="warning" title="calib-light-server was not found">
          <p>
            The Light workspace runs calib-light&apos;s server (an optional tool, as Blender is). Install it from
            calib-light (<code>cargo install --path crates/calib-light-server</code>) or point the setting above at the
            executable. {status.message}
          </p>
          {status.tried.length > 0 && (
            <p className="mt-1 break-all font-mono text-[10px]">Tried: {status.tried.join(", ")}</p>
          )}
        </Callout>
      );
    case "wrong_version":
      return (
        <Callout tone="warning" title={`calib-light-server ${status.version} is not one the studio speaks to`}>
          etendue.toml states the versions whose API this studio uses: {status.range}. {status.exe}
        </Callout>
      );
    case "failed":
      return (
        <Callout tone="error" title="calib-light-server stopped" actions={<StartButton />}>
          <pre className="max-h-40 overflow-auto whitespace-pre-wrap font-mono text-[10px]" data-testid="light-failure">
            {status.message}
          </pre>
        </Callout>
      );
    case "stopped":
      return <Empty action={<StartButton />}>calib-light-server {status.version} is not running.</Empty>;
  }
}

function StartButton() {
  const { busy } = useLight();
  return (
    <Button
      variant="primary"
      size="sm"
      icon={<Play className="size-3.5" />}
      loading={busy === "starting"}
      onClick={() => void startServer()}
    >
      Start calib-light
    </Button>
  );
}

export function LightWorkspace({
  project,
  onOpenSimulate,
}: {
  /** The open project's folder, if it can be written. */
  project: string | null;
  onOpenSimulate: () => void;
}) {
  const light = useLight();
  const native = isTauri();
  const { status, busy } = light;
  // The server starts when the workspace first shows, if it is found and not running.
  useEffect(() => {
    if (!native) return;
    if (status === null) void refreshServer();
    else if (status.state === "stopped" && busy === null) void startServer();
    // Only the first answer starts it: a server stopped here stays stopped.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [native, status === null]);
  const url = serverUrl(light);
  const running = status?.state === "running" ? status : null;
  const showFrame = url !== null && (!native || running?.pages === true);
  return (
    <div className="flex h-full min-h-0 flex-col" data-testid="light-workspace">
      <div className="flex min-w-0 flex-col gap-2 border-b border-line bg-surface px-3 py-2">
        <div className="flex min-w-0 flex-wrap items-center gap-2 text-xs">
          <span className="font-semibold text-fg">calib-light</span>
          {native ? (
            <span data-testid="light-state">
              <StateDot status={status} busy={busy} />
            </span>
          ) : (
            <span className="text-fg-muted">{BROWSER_SERVER}</span>
          )}
          {native && running && (
            <Button
              size="sm"
              variant="ghost"
              icon={<Square className="size-3.5" />}
              loading={busy === "stopping"}
              onClick={() => void stopServer()}
            >
              Stop
            </Button>
          )}
          {native && (
            <Button
              size="sm"
              variant="ghost"
              icon={<RotateCw className="size-3.5" />}
              loading={busy === "checking"}
              onClick={() => void refreshServer()}
            >
              Check again
            </Button>
          )}
          <span className="ml-auto" />
          {native && <ImportStation project={project} onOpenSimulate={onOpenSimulate} />}
        </div>
        {native && (
          <p className="text-[11px] text-fg-muted">
            calib-light&apos;s own pages, framed (ADR 0014, step 1): they keep their own look until they move into the
            studio. They cannot hand a document to the studio yet: export a station document with{" "}
            <code>calib-light station-design --export</code> and import the file here.
          </p>
        )}
        {native && (
          <Disclosure summary="Where the server is found" defaultOpen={status?.state === "not_found"}>
            <Settings exe={light.exe} pages={light.pages} />
          </Disclosure>
        )}
        {light.error && <Callout tone="error">{light.error}</Callout>}
      </div>
      <div className="relative min-h-0 flex-1">
        {showFrame ? (
          <iframe
            title="calib-light"
            src={frameUrl(url)}
            className="absolute inset-0 size-full border-0 bg-surface"
            data-testid="light-frame"
          />
        ) : (
          <div className="flex h-full items-start justify-center overflow-auto p-6">
            <div className="flex w-full max-w-2xl flex-col gap-3">
              {running && !running.pages && (
                <Callout tone="warning" title="The server serves no pages">
                  This calib-light-server was built without its pages (no <code>embed-web</code>). Build
                  calib-light&apos;s web app (<code>cd web &amp;&amp; bun run build</code>), point Pages above at its{" "}
                  <code>web/dist</code>, stop the server and start it again. Scoring from Simulate works without pages.
                </Callout>
              )}
              <NotRunning status={status} />
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
