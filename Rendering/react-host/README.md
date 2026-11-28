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
`rear-angle`, or `rear` to the local URL (for example,
`http://127.0.0.1:5173/?inspection=rear-angle`). These set the initial camera
position; normal drag, return, and screen interaction still work. Use the same
viewport dimensions for before/after screenshots.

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
