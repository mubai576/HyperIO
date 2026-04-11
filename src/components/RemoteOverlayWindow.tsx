import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { LocalDisplayInfo } from "../types";
import { useRemoteWindowStreams } from "../hooks/useRemoteWindowStreams";

const DEFAULT_DISPLAY: LocalDisplayInfo = {
  name: "Local",
  screen_w: 1920,
  screen_h: 1080,
};

export function RemoteOverlayWindow() {
  const surfaces = useRemoteWindowStreams();
  const stageRef = useRef<HTMLDivElement | null>(null);
  const lastLogRef = useRef("");
  const [localDisplay, setLocalDisplay] =
    useState<LocalDisplayInfo>(DEFAULT_DISPLAY);
  const [stageSize, setStageSize] = useState({ width: 1920, height: 1080 });

  useEffect(() => {
    let cancelled = false;

    void invoke<LocalDisplayInfo>("get_overlay_display_info")
      .then((next) => {
        if (!cancelled) {
          setLocalDisplay(next);
        }
      })
      .catch(() => {});

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    document.body.classList.add("overlay-window");
    document.documentElement.classList.add("overlay-window");

    const stage = stageRef.current;
    if (!stage) {
      return () => {
        document.body.classList.remove("overlay-window");
        document.documentElement.classList.remove("overlay-window");
      };
    }

    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      if (!entry) {
        return;
      }
      setStageSize({
        width: entry.contentRect.width,
        height: entry.contentRect.height,
      });
    });
    observer.observe(stage);

    return () => {
      observer.disconnect();
      document.body.classList.remove("overlay-window");
      document.documentElement.classList.remove("overlay-window");
    };
  }, []);

  const displayWidth = Math.max(
    1,
    localDisplay.screen_w ?? DEFAULT_DISPLAY.screen_w ?? 1920
  );
  const displayHeight = Math.max(
    1,
    localDisplay.screen_h ?? DEFAULT_DISPLAY.screen_h ?? 1080
  );
  const desktopWidth = Math.max(1, localDisplay.desktop_w ?? displayWidth);
  const desktopHeight = Math.max(1, localDisplay.desktop_h ?? displayHeight);
  const displayOriginX = localDisplay.origin_x ?? 0;
  const displayOriginY = localDisplay.origin_y ?? 0;
  const scaleX = stageSize.width / desktopWidth;
  const scaleY = stageSize.height / desktopHeight;

  useEffect(() => {
    const summary = surfaces
      .map((surface) => {
        return `${surface.session_id}@(${surface.x},${surface.y}) window=${surface.width}x${surface.height} frame=${surface.frame_width}x${surface.frame_height} crop=${surface.crop_x},${surface.crop_y},${surface.crop_width}x${surface.crop_height}`;
      })
      .join(" | ");
    const message =
      `[overlay-ui] dpr=${window.devicePixelRatio} stage=${Math.round(stageSize.width)}x${Math.round(stageSize.height)} display=${displayWidth}x${displayHeight} origin=${displayOriginX},${displayOriginY} desktop=${desktopWidth}x${desktopHeight} surfaces=${surfaces.length}` +
      (summary ? ` ${summary}` : "");
    if (lastLogRef.current === message) {
      return;
    }
    lastLogRef.current = message;
    void invoke("log_console_line", { message }).catch(() => {});
  }, [
    desktopHeight,
    desktopWidth,
    displayHeight,
    displayOriginX,
    displayOriginY,
    displayWidth,
    stageSize.height,
    stageSize.width,
    surfaces,
  ]);

  return (
    <div className="overlay-shell">
      <div className="overlay-stage" ref={stageRef}>
        {surfaces.map((surface) => {
          const safeFrameWidth = Math.max(surface.frame_width, 1);
          const safeFrameHeight = Math.max(surface.frame_height, 1);
          const logicalVisibleWidth =
            (surface.width * surface.crop_width) / safeFrameWidth;
          const logicalVisibleHeight =
            (surface.height * surface.crop_height) / safeFrameHeight;
          const logicalCropOffsetX =
            (surface.width * surface.crop_x) / safeFrameWidth;
          const logicalCropOffsetY =
            (surface.height * surface.crop_y) / safeFrameHeight;

          return (
            <div
              className="overlay-surface"
              key={surface.session_id}
              style={{
                left: (displayOriginX + surface.x) * scaleX,
                top: (displayOriginY + surface.y) * scaleY,
                width: logicalVisibleWidth * scaleX,
                height: logicalVisibleHeight * scaleY,
              }}
            >
              {surface.preview_data_url ? (
                <img
                  className="overlay-surface-image"
                  src={surface.preview_data_url}
                  alt={surface.title}
                  draggable={false}
                  style={{
                    width: surface.width * scaleX,
                    height: surface.height * scaleY,
                    transform: `translate(${-logicalCropOffsetX * scaleX}px, ${-logicalCropOffsetY * scaleY}px)`,
                  }}
                />
              ) : null}
            </div>
          );
        })}
      </div>
    </div>
  );
}
