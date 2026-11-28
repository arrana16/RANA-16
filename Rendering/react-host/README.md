# Rust renderer React host

This app mounts the existing `rust_rendering` crate as a WebAssembly component.

## Run locally

```sh
cd react-host
npm install
npm run dev
```

`npm run dev` first uses `wasm-pack` to compile `../rust_rendering` for
`wasm32-unknown-unknown`, then Vite serves the React application. The Rust
renderer attaches to the canvas with `id="canvas"` in `src/RendererCanvas.jsx`.

For a production bundle, use `npm run build`.

## Repeatable inspection views

For visual comparisons, append `?inspection=front`, `front-angle`, `side`,
`rear-angle`, `front-right`, or `rear` to the local URL (for example,
`http://127.0.0.1:5173/?inspection=rear-angle`). These set the initial camera
position; normal drag, return, and screen interaction still work. Use the same
viewport dimensions for before/after screenshots.

To measure browser animation pacing, add `&benchmark=1` to an inspection URL.
This renders continuously for 12 seconds and reports requestAnimationFrame
intervals after a two-second warm-up, alongside a renderer submission count
(rounded to batches of 30). Keep the tab visible. The result is an end-to-end
browser pacing check, not an isolated GPU-time measurement.

For a continuous motion check, use `?inspection=orbit`. The device makes one
12-second turn and stops; dragging interrupts the inspection turn.

For closer inspection, add `&inspection_zoom=1.5` to an inspection URL. The
scale is limited to 1–1.8; the frame may intentionally crop the device.

For compatibility checks, add `&backend=webgl` to an inspection URL to force
WebGL instead of the browser's preferred WebGPU backend.

## HTML screen example

The device displays a small React website with Home, About, and Projects pages.
Click the screen to zoom in and use its navigation. Scroll the About page to
see its formatted article. Use the arrow in the screen's top bar or Escape to
zoom out, then drag the device to orbit it.

The website is a live HTML layer projected onto the screen using the same
camera matrix as the Rust renderer. Its layout and SVG icons live in
`src/DevicePage.jsx` and `src/styles.css`. The projected HTML is interactive
when zoomed in. React currently owns its page state. This example does not yet
connect the device's physical buttons to website navigation. The HTML layer is
composited over the 3D canvas, so it does not receive the glass shader's
reflections or per-pixel depth occlusion.
