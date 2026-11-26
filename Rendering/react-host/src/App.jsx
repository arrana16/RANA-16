import RendererCanvas from "./RendererCanvas";

export default function App() {
  return (
    <main>
      <header>
        <p className="eyebrow">React host</p>
        <h1>Rust renderer in WebAssembly</h1>
        <p>The canvas below is owned by the existing <code>winit</code> renderer.</p>
      </header>
      <RendererCanvas />
    </main>
  );
}
