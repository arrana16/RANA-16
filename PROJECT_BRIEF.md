# Personal website: RANA-16 device preview

## Vision

Build a personal website that acts as an interactive preview of the existing RANA-16 handheld device. The primary view is zoomed in on the device screen so visitors can comfortably use it with a mouse and keyboard. Visitors can zoom out to inspect the full device and operate its physical controls.

The site begins with a compelling boot sequence, then shows a home screen that behaves like an app launcher. Each app is related to Abdur Rahman Rana. The specific app lineup and content can be decided during development. One or two games or Easter eggs are possible later; they are not required for the first version.

## Technical direction

- Keep the current RANA-16 device and its overall visual design.
- Use Rust and wgpu to render the 3D device **and everything on its screen**, including UI elements.
- Ordinary web elements are acceptable for text in the HTML shell around the device.
- Build a small, easy-to-use Rust UI framework so future screens and apps can be composed from reusable elements. Let its interface develop through the boot screen, launcher, and first app.
- The existing `Rendering/rust_rendering` crate and `Rendering/react-host` browser host are starting points. The Rust project currently has a window and event loop, but does not yet draw through wgpu. The separate `temp-site` is a visual/interaction reference built with Three.js, not the target rendering implementation.

## Required interaction

- Users can move between a readable close view of the screen and a full-device view.
- Mouse and keyboard can operate the on-screen UI.
- The device's physical controls are clickable and perform the corresponding actions.
- A press must be visibly shown on the device: the button depresses and returns to its released position. The interaction should work while viewing the full device.
- The current exported GLB has only two nodes (`Cube` and `Glass_Dark`); its buttons are combined with the body mesh. Independent button movement will require separating the controls in the model or adding separate button geometry. This asset work belongs early in development.

## Development style and timeframe

The user is comfortable with Rust but is less familiar with graphics programming and wgpu. They want to learn by building, without a comprehensive tutorial or overly detailed instructions. For each step, provide only enough context to start, a concrete objective, and a way to check the result. Let the user work out the implementation and ask for hints when needed. Aim for a working core experience in roughly ten days.

## Ten-day outline

| Day | Goal | Checkpoint |
| --- | --- | --- |
| 1 | Make the Rust renderer draw to the browser canvas and handle resizing. | A stable wgpu-rendered image appears in the page. |
| 2 | Prepare and render the current RANA-16 model, including independent button geometry. | The device appears and its controls can be moved independently. |
| 3 | Add a camera for a readable screen view and full-device inspection. | Zooming moves between the screen and the whole device. |
| 4 | Render the device screen from Rust into a texture on the model. | A test image appears on the device screen at both zoom levels. |
| 5 | Build initial reusable UI pieces for text, shapes, and layout. | A screen can be composed without manually placing every element. |
| 6 | Add UI input, navigation, and pressed/released control state. | Mouse and keyboard can focus and activate an element; controls have an interaction state. |
| 7 | Build the boot sequence and app launcher. | Loading the site leads from boot to a usable home screen. |
| 8 | Connect physical button clicks to actions and visible button motion. | A visitor can zoom out, press a button, see it move, and see the device respond. |
| 9 | Build one small personal app using the UI framework. | The app opens, displays real content, and returns home. |
| 10 | Integrate and refine across screen sizes and input methods. | A new visitor can complete the core journey in the browser. |

The days are a target, not fixed gates. Model loading, text rendering, and button geometry may need more time. Preserve the working core experience if the schedule shifts.

## Decisions still open

- Which personal apps belong in the launcher, and what content each contains.
- The exact boot sequence design.
- Whether and when to add games or Easter eggs.
- Final HTML shell copy and layout.
