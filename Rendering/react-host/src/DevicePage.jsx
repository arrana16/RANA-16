import { useEffect, useRef, useState } from "react";

const pages = {
  home: { title: "Home", eyebrow: "YOUR DESKTOP" },
  about: { title: "A little about me", eyebrow: "ABOUT" },
  projects: { title: "Things in progress", eyebrow: "PROJECTS" },
};

function Icon({ name }) {
  const paths = {
    home: <><path d="M4 11 12 4l8 7"/><path d="M6.5 10v9h11v-9M10 19v-5h4v5"/></>,
    about: <><circle cx="12" cy="8" r="3"/><path d="M5.5 20c.3-4 2.5-6 6.5-6s6.2 2 6.5 6"/></>,
    projects: <><rect x="4" y="5" width="16" height="14" rx="2"/><path d="M4 9h16M8 14h3m3 0h2"/></>,
    arrow: <><path d="M5 12h14M14 7l5 5-5 5"/></>,
  };
  return <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">{paths[name]}</svg>;
}

export default function DevicePage() {
  const [page, setPage] = useState("home");
  const content = useRef(null);
  useEffect(() => { content.current?.scrollTo(0, 0); }, [page]);

  function zoomOut() {
    const canvas = document.getElementById("canvas");
    canvas?.focus();
    canvas?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", code: "Escape", bubbles: true }));
    canvas?.dispatchEvent(new KeyboardEvent("keyup", { key: "Escape", code: "Escape", bubbles: true }));
  }

  return (
    <div id="device-html-screen" className="device-html-screen" aria-label="RANA-16 example website" onKeyDown={(event) => { if (event.key === "Escape") { event.stopPropagation(); zoomOut(); } }}>
      <div className="screen-topbar">
        <span className="brand-mark">R<span>16</span></span>
        <span className="topbar-title">RANA / PERSONAL COMPUTER</span>
        <button className="zoom-out" onClick={zoomOut} aria-label="Zoom out to device">↗</button>
      </div>
      <div className="screen-layout">
        <nav className="screen-nav" aria-label="Pages">
          {Object.entries(pages).map(([id, item]) => (
            <button key={id} className={page === id ? "nav-item active" : "nav-item"} onClick={() => setPage(id)} aria-current={page === id ? "page" : undefined}>
              <Icon name={id} /><span>{item.title === "A little about me" ? "About" : item.title === "Things in progress" ? "Projects" : item.title}</span>
            </button>
          ))}
          <div className="nav-footer"><span className="status-dot" /> ONLINE</div>
        </nav>
        <main className="screen-content" ref={content} tabIndex={0}>
          <div className="page-eyebrow"><span /> {pages[page].eyebrow}</div>
          {page === "home" && <>
            <h1>A small window<br /><em>into my world.</em></h1>
            <p className="intro">A collection of ideas, projects, and things I’m figuring out along the way.</p>
            <div className="home-cards">
              <button className="page-card" onClick={() => setPage("about")}><Icon name="about" /><span><strong>About me</strong><small>Who’s behind the screen</small></span><Icon name="arrow" /></button>
              <button className="page-card" onClick={() => setPage("projects")}><Icon name="projects" /><span><strong>Projects</strong><small>Experiments &amp; ideas</small></span><Icon name="arrow" /></button>
            </div>
            <p className="page-note">A LITTLE CORNER OF THE INTERNET · 2026</p>
          </>}
          {page === "about" && <article>
            <h1>A little<br /><em>about me.</em></h1>
            <p className="lead">Hello! I’m Abdur Rahman, and I like making things that bring software and physical objects together.</p>
            <h2>Curious by design</h2>
            <p>This little device is an experiment in making a personal website feel like a place you can explore. It combines a three-dimensional object with the familiar building blocks of the web.</p>
            <blockquote>“The best projects start with a question and leave room to play.”</blockquote>
            <h2>What you’ll find here</h2>
            <p>Notes on projects, works in progress, and the details that made them interesting. Some ideas begin on paper, some in code, and others somewhere in between.</p>
            <p className="page-note">END OF PAGE · THANKS FOR READING</p>
          </article>}
          {page === "projects" && <article>
            <h1>Things in<br /><em>progress.</em></h1>
            <p className="lead">A few ideas taking shape, one detail at a time.</p>
            <div className="project-entry"><span>01 / INTERFACE</span><h2>RANA-16</h2><p>An interactive handheld device for exploring this corner of the web.</p><span className="project-tag">IN PROGRESS</span></div>
            <div className="project-entry"><span>02 / EXPLORATION</span><h2>More to come</h2><p>A space for future experiments in design, code, and everything in between.</p></div>
          </article>}
        </main>
      </div>
    </div>
  );
}
