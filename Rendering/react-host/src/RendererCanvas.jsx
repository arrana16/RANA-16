import { useEffect, useState } from "react";
import DevicePage from "./DevicePage";

export default function RendererCanvas() {
  const [failed, setFailed] = useState(false);
  const [benchmark, setBenchmark] = useState(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    let active = true;
    let frame = 0;
    let revealTimer;
    const startedAt = performance.now();
    const canvas = document.getElementById("canvas");
    const observer = new MutationObserver(() => {
      if (canvas.hasAttribute("data-renderer-error")) {
        setFailed(true);
        observer.disconnect();
      } else if (canvas.hasAttribute("data-renderer-ready")) {
        observer.disconnect();
        const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        revealTimer = window.setTimeout(() => setReady(true), reducedMotion ? 0 : Math.max(0, 1600 - (performance.now() - startedAt)));
      }
    });
    observer.observe(canvas, { attributes: true, attributeFilter: ["data-renderer-ready", "data-renderer-error"] });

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
      clearTimeout(revealTimer);
      observer.disconnect();
    };
  }, []);

  return (
    <div className={`renderer-shell ${ready ? "is-ready" : ""} ${failed ? "has-failed" : ""}`}>
      <canvas
        id="canvas"
        aria-label="RANA-16 device. Drag to orbit. Tap the device for a closer controls view, drag the slider to scroll, and press the button above it to switch to brightness. Click the screen to zoom in and interact with the website. Click outside the screen or press Escape to zoom out."
        tabIndex={ready ? 0 : -1}
        aria-hidden={!ready}
        onPointerDown={(event) => event.currentTarget.focus({ preventScroll: true })}
        onKeyDown={(event) => {
          if (event.key === " " || event.key === "Enter") event.preventDefault();
        }}
      />
      {benchmark && <output className="benchmark-result">{benchmark}</output>}

      <DevicePage />
      {!failed && <div className="loading-overlay" role="status" aria-hidden={ready} aria-label={ready ? "Device loaded" : "Loading device"}>
        <svg className="loading-outline" viewBox="0 0 380 520" fill="none" aria-hidden="true">
          <rect className="outline-body" x="3" y="3" width="374" height="514" rx="48" pathLength="1" />
          <path className="outline-details" pathLength="1" d="M3 233 Q3 282 51 282 H329 Q377 282 377 233 M49 47 H331 V235 H49 Z M47 258 H92 M127 258 H172 M207 258 H252 M287 258 H332 M101 321 V414 M54 368 H148 M100 346 A22 22 0 1 0 100 390 A22 22 0 1 0 100 346 M248 337 H296 M248 369 H296 M248 401 H296 M338 328 V452" />
        </svg>
        <div className="loading-message"><span>Loading</span><div className="loading-pill"><div /></div></div>
      </div>}
      {failed && <p className="renderer-error" role="alert">The RANA-16 renderer could not start. Please refresh to try again.</p>}
    </div>
  );
}
