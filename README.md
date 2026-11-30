# RANA-16

RANA-16 is an interactive personal website built around a 3D handheld device. Its screen opens a desktop with About, Projects, Resume, and Photos, while the modeled buttons and directional pad provide another way to navigate.

Visit [rana-16.vercel.app](https://rana-16.vercel.app/).

The device is rendered with Rust and wgpu, compiled to WebAssembly. A React interface is projected onto its screen, and Vite bundles the browser app.

## Run locally

You'll need Node.js and npm, a Rust toolchain with the `wasm32-unknown-unknown` target, and `wasm-pack`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack --locked
cd Rendering/react-host
npm ci
npm run dev
```

Open the local URL printed by Vite. The first build compiles the Rust renderer and may take a few minutes. Run `npm run build` from the same directory to create a production bundle in `dist/`.

## Explore the site

Click the screen to zoom in and interact with the desktop. Click outside the device or press Escape to return. The four buttons below the screen open the desktop sections; the directional pad and center button navigate and select. The physical controls also respond to pointer input.

## Repository layout

- `Rendering/react-host/` — React interface, Vite host, content, and local project editor.
- `Rendering/rust_rendering/` — Rust/wgpu renderer and control-mapping tools.
- `CAD/` — device models and design assets.
- `PROJECT_BRIEF.md` — original project vision and development outline.

See the [React host README](Rendering/react-host/README.md) for control details, inspection views, and instructions for editing projects and gallery content.

## Deployment

The site is hosted on Vercel and connected to this repository. Pushes to `main` trigger a production build; Vercel builds the Rust renderer and the Vite app from the repository.
