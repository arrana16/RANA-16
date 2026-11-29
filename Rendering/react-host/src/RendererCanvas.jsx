import { useEffect, useState } from "react";
import DevicePage from "./DevicePage";

export default function RendererCanvas() {
  const [failed, setFailed] = useState(false);
  const [benchmark, setBenchmark] = useState(null);

  useEffect(() => {
    let active = true;
    let frame = 0;

    function measureFramePacing() {
      const intervals = [];
      let first = 0;
      let previous = 0;
      let startingFrames;
      const renderedFrames = () => Number(document.getElementById("canvas").dataset.renderedFrames || 0);
      function sample(now) {
        if (!first) first = now;
        // Allow the GPU and wasm renderer to initialize before sampling.
        if (now - first >= 2000 && previous) {
          if (startingFrames === undefined) startingFrames = renderedFrames();
          intervals.push(now - previous);
        }
        previous = now;
        if (now - first < 9000) {
          frame = requestAnimationFrame(sample);
        } else if (active && intervals.length) {
          intervals.sort((a, b) => a - b);
          const percentile = (p) => intervals[Math.min(intervals.length - 1, Math.floor(intervals.length * p))];
          const frames = renderedFrames() - startingFrames;
          setBenchmark(`Frame intervals: median ${percentile(0.5).toFixed(1)} ms, p95 ${percentile(0.95).toFixed(1)} ms; ${intervals.filter((n) => n > 25).length}/${intervals.length} over 25 ms; approximately ${frames} renderer frames submitted`);
        }
      }
      frame = requestAnimationFrame(sample);
    }

    async function startRenderer() {
      try {
        const wasm = await import("../pkg/rust_renderer.js");
        await wasm.default();
        if (!active) return;
        wasm.start();
        if (new URLSearchParams(window.location.search).get("benchmark") === "1") measureFramePacing();
      } catch (error) {
        console.error("Unable to start the Rust renderer", error);
        if (active) setFailed(true);
      }
    }

    startRenderer();
    return () => {
      // winit owns a long-lived event loop. This component is intended to stay
      // mounted for the lifetime of the page.
      active = false;
      cancelAnimationFrame(frame);
    };
  }, []);

  return (
    <>
      <canvas
        id="canvas"
        aria-label="RANA-16 device. Drag to orbit. Tap the device for a closer controls view, drag the slider to scroll, and press the button above it to switch to brightness. Click the screen to zoom in and interact with the website. Click outside the screen or press Escape to zoom out."
        tabIndex={0}
        onPointerDown={(event) => event.currentTarget.focus({ preventScroll: true })}
        onKeyDown={(event) => {
          if (event.key === " " || event.key === "Enter") event.preventDefault();
        }}
      />
      {benchmark && <output className="benchmark-result">{benchmark}</output>}

      <DevicePage />
      {failed && <p className="renderer-error" role="alert">The RANA-16 renderer could not start.</p>}
    </>
  );
}
