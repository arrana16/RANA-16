import { createRoot } from "react-dom/client";
import App from "./App";
import "./styles.css";

// Deliberately omit StrictMode: its development-only effect replays would try
// to start winit's long-lived event loop twice.
createRoot(document.getElementById("root")).render(<App />);
