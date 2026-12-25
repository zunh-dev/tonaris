import { useLocation } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import { frame, overview, type Camera, type Frame } from "./map-layout";

// Keep a bounded, in-memory camera per history entry. No names or collection records survive a visit.
// Fit returns to overview. Only the initial visit should trace lines and fade in links.
const openingView: Camera = { ...overview };
const views = new Map<string, Camera>();
const limit = (n: number) => Math.max(-1, Math.min(1, n));
type Pointer = { x: number; y: number };

function move(camera: Camera, f: Frame, factor: number, from: Pointer, to = from): Camera {
  const zoom = Math.max(1, Math.min(8192, camera.zoom * factor));
  if (zoom === 1 && factor < 1) return overview;
  return {
    zoom,
    x: limit(camera.x + (from.x / camera.zoom - to.x / zoom) / f.rx),
    y: limit(camera.y + (from.y / camera.zoom - to.y / zoom) / f.ry),
    ...(camera.target && { target: camera.target }),
  };
}

function gesture(points: Map<number, Pointer>) {
  const [a, b] = points.values();
  if (!a || !b) return { center: a!, distance: 0 };
  return {
    center: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
    distance: Math.hypot(a.x - b.x, a.y - b.y),
  };
}

export function useCamera(accountId: string) {
  const key = useLocation({ select: (l) => accountId + ":" + l.state.key });
  const [camera, setCamera] = useState(() => views.get(key) ?? openingView);
  const [bounds, setBounds] = useState(() => frame(0, 0));
  const surface = useRef<HTMLDivElement>(null);
  useEffect(() => {
    views.set(key, camera);
    if (views.size > 50) views.delete(views.keys().next().value!);
  }, [key, camera]);
  useEffect(() => {
    const el = surface.current!;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setBounds(frame(entry.contentRect.width, entry.contentRect.height));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const el = surface.current!;
    const points = new Map<number, Pointer>();
    let dragged = false;
    const relative = (event: MouseEvent) => {
      const rect = el.getBoundingClientRect();
      return {
        x: event.clientX - rect.left - rect.width / 2,
        y: event.clientY - rect.top - rect.height / 2,
      };
    };
    function wheel(event: WheelEvent) {
      if (event.ctrlKey || event.metaKey) return;
      event.preventDefault();
      const p = relative(event);
      const delta = event.deltaY * (event.deltaMode === 0 ? 1 : 16);
      setCamera((c) => move(c, bounds, Math.exp(-delta * 0.002), p));
    }
    function down(event: PointerEvent) {
      if (event.button !== 0 || points.size >= 2) return;
      points.set(event.pointerId, relative(event));
      dragged = points.size > 1;
    }
    function drag(event: PointerEvent) {
      const start = points.get(event.pointerId);
      if (!start) return;
      const p = relative(event);
      if (!dragged && Math.hypot(p.x - start.x, p.y - start.y) < 5) return;
      dragged = true;
      el.setPointerCapture(event.pointerId);
      const before = gesture(points);
      points.set(event.pointerId, p);
      const after = gesture(points);
      const factor = before.distance && after.distance ? after.distance / before.distance : 1;
      setCamera((c) => move(c, bounds, factor, before.center, after.center));
    }
    function end(event: PointerEvent) {
      points.delete(event.pointerId);
    }
    function suppress(event: MouseEvent) {
      if (dragged && event.detail) {
        event.preventDefault();
        event.stopPropagation();
      }
    }
    el.addEventListener("wheel", wheel, { passive: false });
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", drag);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
    el.addEventListener("click", suppress, true);
    return () => {
      el.removeEventListener("wheel", wheel);
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", drag);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      el.removeEventListener("click", suppress, true);
    };
  }, [bounds]);

  function zoomBy(factor: number) {
    setCamera((c) => move(c, bounds, factor, { x: 0, y: 0 }));
  }
  return { surface, bounds, camera, setCamera, zoomBy, opening: camera === openingView };
}
