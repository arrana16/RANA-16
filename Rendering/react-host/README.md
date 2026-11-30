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

## Projected HTML screen

The React desktop is projected onto the device screen using the same camera
matrix as the Rust renderer. Click the screen to zoom in and interact; press
Escape or click outside the screen to zoom back out. The HTML layer is
composited over the 3D canvas. A transparent screen-aligned glass treatment
adds highlights and inset shading while preserving interaction; it is not the
renderer’s physical glass shader and does not provide per-pixel depth occlusion. In the full-device view, press and hold the modeled controls to see them move.
Tapping the device body or using a physical control opens a closer view of the whole device; it stays
open for further controls. Press Escape or click outside the device to return.
The four buttons beneath the screen select About, Projects, Resume, and Photos
from left to right. The directional pad moves the on-screen highlight and the
center button activates it. The small button below-left of the D-pad goes back
from a selected photo or the resume viewer. On a scrollable reading area, up and down scroll,
and the center button selects links within the area. The four round buttons open the labeled GitHub, Twitter,
LinkedIn, and email destinations. The slider scrolls the current
page by default; press the round button above it to switch between scroll and
brightness. The indicator beside the screen shows the current mode and value.

Each control emits a `rana-control` CustomEvent on the canvas on press and
release. Listen for `event.detail.control` and `event.detail.pressed` to use
these inputs elsewhere:

```js
document.getElementById('canvas').addEventListener('rana-control', event => {
  const { control, pressed } = event.detail;
  // For example: control === 'enter' && pressed
});
```

Control names are `up`, `left`, `down`, `right`, `enter`, `button-1` through
`button-4`, `back`, `toggle`, `slider`, `l1`, `l2`, `r1`, `r2`, and `top`.
A cancelled gesture emits a release with `event.detail.cancelled` set to true;
social links open only on an uncancelled release. Slider changes emit a `rana-slider`
CustomEvent on the canvas, with a normalized `event.detail.value` from 0 (bottom)
to 1 (top). The slider also emits the usual `rana-control` press and release.
The control-triangle map is
created from the named groups in the source OBJ and the rendered GLB. After
changing either asset, regenerate it from the repository root with
`python3 Rendering/rust_rendering/tools/generate_control_map.py` and verify
the controls visually.

## Personal desktop content

The projected screen opens the Aqua desktop with About, Projects, Resume, and
Photos. Escape returns to the device view. The résumé uses `public/assets/resume.pdf` and a rendered preview image at
`public/assets/resume-preview.png`. When replacing the PDF, regenerate the
preview with `pdftoppm -f 1 -l 1 -r 150 -png -singlefile public/assets/resume.pdf public/assets/resume-preview`.

### Project editor

Run `npm install` once, then `npm run editor` and open the local URL printed in
the terminal. If the default port is in use, the editor chooses another one.
The editor lets you create, edit, preview, and delete projects in
`src/projects`. Use the image buttons or drag and drop an image onto the cover field or
Markdown editor to add it, and select text before using the bold or italic buttons. Uploaded
images are saved immediately under `public/assets/projects`; save the project to
keep the image reference. Saving updates the Markdown files directly; it does not publish
the site. Restart or rebuild the site after adding a project.

### Adding a project

Create a `.md` file in `src/projects`. Vite discovers it at build time; no
component changes are needed. Project entries link to the URL in `repository`; the Markdown body remains available for future write-ups. Each file begins with YAML front matter:

```md
---
title: "Project name"
description: "A short preview."
category: "Software"
repository: "https://github.com/example/project"
image: "/assets/project-cover.jpg"
---

Write the project story in **Markdown**. [Links](https://example.com), lists,
headings, code blocks, and images are supported.
```

`image` is optional and can also be an HTTPS URL. The Markdown body is retained in the source file. The initial entries are provisional summaries from
public GitHub repository metadata and READMEs, so edit them as desired. Rebuild
or restart the dev server after adding files.

### Gallery photos

`src/gallery-places.json` groups the RANA-16 album photos by destination. Its
map positions are approximate destination coordinates expressed as percentages
on the world map. Photos live in `public/assets/gallery` and have their embedded
metadata removed. Add filenames to a place's `photos` array to include them;
the region filters and photo navigation are generated from this data.
