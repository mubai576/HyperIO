import type { VirtualCursorState } from "../types";

type CursorOverlayProps = {
  cursor: VirtualCursorState;
  enabled: boolean;
};

export function CursorOverlay({ cursor, enabled }: CursorOverlayProps) {
  if (!enabled || !cursor.visible) {
    return null;
  }

  return (
    <div
      className="virtual-cursor"
      aria-hidden="true"
      style={{
        transform: `translate(${cursor.x}px, ${cursor.y}px)`,
      }}
    />
  );
}
