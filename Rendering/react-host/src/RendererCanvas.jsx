import { useEffect, useState } from "react";
import DevicePage from "./DevicePage";

export default function RendererCanvas() {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;

    async function startRenderer() {
      try {
        const wasm = await import("../pkg/rust_renderer.js");
        await wasm.default();
        if (!active) return;
        wasm.start();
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
    };
  }, []);

  return (
    <>
      <canvas
        id="canvas"
        aria-label="RANA-16 device. Drag to orbit. Click the screen to zoom in and interact with the website. Press Escape to zoom out."
        tabIndex={0}
        onPointerDown={(event) => event.currentTarget.focus({ preventScroll: true })}
        onKeyDown={(event) => {
          if (event.key === " " || event.key === "Enter") event.preventDefault();
        }}
      />
      <DevicePage />
      {failed && <p className="renderer-error" role="alert">The RANA-16 renderer could not start.</p>}
    </>
  );
}
