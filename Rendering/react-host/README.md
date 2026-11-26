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
