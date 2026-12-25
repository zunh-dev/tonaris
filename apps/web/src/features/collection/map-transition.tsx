import { useLayoutEffect, useRef, useState, type ReactNode } from "react";

import type { Camera } from "./map-layout";

type Scene = { scope: string; children: ReactNode; camera: Camera; height: number };
const motion = { duration: 360, easing: "cubic-bezier(0.2, 0, 0, 1)" };

function positions(layer: HTMLElement) {
  const links = new Map<string, { el: HTMLElement; x: number; y: number }>();
  for (const el of layer.querySelectorAll<HTMLElement>("[data-map-id]")) {
    const rect = el.getBoundingClientRect();
    links.set(el.dataset.mapId!, { el, x: rect.x + rect.width / 2, y: rect.y + rect.height / 2 });
  }
  return links;
}

// Keep the outgoing scene inert just for the change of center. The current layer stays mounted
// during ordinary drags, zooms and live edits, so none of those replay the flight.
export function MapTransition({ scope, children, camera, height }: Scene) {
  const current = useRef<HTMLDivElement>(null);
  const leaving = useRef<HTMLDivElement>(null);
  const previous = useRef<Scene>(null);
  const [outgoing, setOutgoing] = useState<Scene>();

  useLayoutEffect(() => {
    const last = previous.current;
    previous.current = { scope, children, camera, height };
    if (!last) return;
    if (last.scope === scope) {
      // A search or a zoom takes over immediately, even during the animation.
      if (last.camera !== camera) setOutgoing(undefined);
      return;
    }
    const layer = current.current!;
    const destination =
      layer.querySelector<HTMLElement>(`[data-map-id="${last.scope}"]`) ??
      layer.querySelector<HTMLElement>("[data-center]");
    destination?.focus({ preventScroll: true });
    setOutgoing(matchMedia("(prefers-reduced-motion: reduce)").matches ? undefined : last);
  }, [scope, children, camera, height]);

  useLayoutEffect(() => {
    if (!outgoing) return undefined;
    const prior = leaving.current!;
    const layer = current.current!;
    const before = positions(prior);
    const after = positions(layer);
    const start = before.get(scope);
    const end = after.get(outgoing.scope);
    const running: Animation[] = [];
    // Shared nodes travel between their two positions. New nodes emerge from the selected
    // folder. On the way back its center becomes a child again.
    for (const [id, point] of after) {
      const old = before.get(id);
      const from = old ?? start;
      if (old) old.el.style.visibility = "hidden";
      const dx = from ? from.x - point.x : 0;
      const dy = from ? from.y - point.y : 0;
      const scale = old ? (id === scope ? 0.62 : id === outgoing.scope ? 1.45 : 1) : 0.72;
      running.push(
        point.el.animate(
          [
            { transform: `translate(${dx}px,${dy}px) scale(${scale})`, opacity: old ? 1 : 0 },
            { transform: "none", opacity: 1 },
          ],
          { ...motion, id: "map-flight" },
        ),
      );
    }
    const svg = layer.querySelector("svg")!;
    running.push(
      svg.animate(
        [
          { opacity: 0, transform: end ? "scale(1.05)" : "scale(.68)" },
          { opacity: 1, transform: "none" },
        ],
        motion,
      ),
    );
    const fade = prior.animate(
      [
        { opacity: 1, transform: "none" },
        { opacity: 0, transform: end ? "scale(.82)" : "scale(1.06)" },
      ],
      { ...motion, easing: "cubic-bezier(0.4, 0, 1, 1)", fill: "forwards" },
    );
    running.push(fade);
    fade.onfinish = () => setOutgoing(undefined);
    return () => {
      fade.onfinish = null;
      for (const a of running) a.cancel();
    };
  }, [outgoing, scope]);

  function finish() {
    if (outgoing) setOutgoing(undefined);
  }
  return (
    <div className="absolute inset-0" onPointerDownCapture={finish} onWheelCapture={finish}>
      {outgoing && (
        <div
          inert
          aria-hidden
          className="pointer-events-none absolute inset-x-0 bottom-0"
          style={{ height: outgoing.height }}
          ref={leaving}
          key={"old:" + outgoing.scope}
        >
          {outgoing.children}
        </div>
      )}
      <div className="absolute inset-0" data-current-map ref={current} key={scope}>
        {children}
      </div>
    </div>
  );
}
