import { createRoot } from "react-dom/client";
import RendererCanvas from "./RendererCanvas";
import "./styles.css";

// Deliberately omit StrictMode: its development-only effect replays would try
// to start winit's long-lived event loop twice.
createRoot(document.getElementById("root")).render(<RendererCanvas />);
