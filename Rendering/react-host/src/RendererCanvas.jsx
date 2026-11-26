import { useEffect, useState } from "react";

export default function RendererCanvas() {
  const [status, setStatus] = useState("Loading Rust renderer…");

  useEffect(() => {
    let active = true;

    async function startRenderer() {
      try {
        // `wasm-pack --target web` generates this module. Initializing it after
        // mount ensures winit can find the canvas in the document.
        const wasm = await import("../pkg/rust_renderer.js");
        await wasm.default();
        if (!active) return;
        wasm.start();
        setStatus("Renderer is running");
      } catch (error) {
        console.error("Unable to start the Rust renderer", error);
        if (active) setStatus("Unable to start the renderer — see the browser console.");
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
    <section className="renderer" aria-label="Rust renderer">
      <canvas id="canvas" aria-label="Rust WebAssembly renderer" />
      <p role="status">{status}</p>
    </section>
  );
}
