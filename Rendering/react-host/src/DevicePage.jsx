import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { marked } from 'marked';
import DOMPurify from 'dompurify';
import { parse } from 'yaml';
import './device-app.css';
import { places } from './gallery-data';
import { createControlNavigation } from './control-navigation';

const assets = `${import.meta.env.BASE_URL}assets/`;
const files = import.meta.glob('./projects/*.md', { eager: true, query: '?raw', import: 'default' });
const projects = Object.entries(files).map(([path, source]) => {
  const match = source.match(/^---\s*\n([\s\S]*?)\n---\s*\n?([\s\S]*)$/);
  if (!match) throw new Error(`Missing front matter in ${path}`);
  return { ...parse(match[1]), body: match[2], id: path };
});


function About() {
  return <div className="about-layout"><aside className="about-sidebar"><div className="photo-mount"><div className="portrait-crop"><img className="portrait" src={`${assets}portrait.png`} alt="Abdur-Rahman Rana" /></div></div><div className="origin"><img src={`${assets}globe.svg`} alt=""/><img src={`${assets}flag-canada.png`} alt="Canada"/><img src={`${assets}flag-pakistan.png`} alt="Pakistan"/></div><div className="location"><img src={`${assets}location.svg`} alt=""/> between atl/yyz</div></aside><div className="about-copy"><h1>Abdur-Rahman Rana</h1><p>I’m currently studying CS @ <strong className="tech">Georgia Tech</strong> and creative director @ <a className="sxgt" href="https://www.sxgt.org/" target="_blank" rel="noreferrer"><strong>SXGT</strong></a>. I’m interested in ML systems, HPC and HCI.</p><p>Last summer I worked at <a className="ditto" href="https://www.ditto.com/" target="_blank" rel="noreferrer"><strong>Ditto</strong></a> (not the dating app lol), where I built LangGraph agents, evals and backends.</p><p>If you want to reach out, send a message on <a href="https://x.com/durrana16" target="_blank" rel="noreferrer">twitter</a>, <a href="https://www.linkedin.com/in/abdur-rahman-rana-3b910928b/" target="_blank" rel="noreferrer">linkedin</a> or <a href="mailto:abdurrahman.rana0216@gmail.com">email</a>.</p></div></div>;
}
function Projects({ selected, setSelected, detail, setDetail }) {
  const project = projects[selected];
  if (!project) return <p>No projects yet. Add a Markdown file to src/projects.</p>;
  if (detail) return <div className="article-scroll" key={project.id} data-control-scroll tabIndex={0} aria-label="Project article, scroll to read"><div className="article-hero"><img src={project.image || `${assets}device.png`} alt=""/><div><h1>{project.title}</h1><p>{project.description}</p></div></div><article className="markdown" dangerouslySetInnerHTML={{ __html: DOMPurify.sanitize(marked.parse(project.body)) }} /><button className="small-button article-back" onClick={() => setDetail(false)}>‹ &nbsp;Back to projects</button></div>;
  return <div className="projects-layout"><div className="project-preview"><div className="preview-heading"><b>PROJECTS</b><span>{selected + 1} / {projects.length}</span></div><img src={project.image || `${assets}device.png`} alt=""/><strong>{project.title}</strong><span>{project.description}</span></div><div className="project-library"><div className="library-heading"><b>PROJECTS</b><span>{projects.length} items</span></div><div className="project-list">{projects.map((item, i) => <button key={item.id} onClick={() => { if (i === selected || window.matchMedia('(max-width: 600px) and (orientation: portrait)').matches) { setSelected(i); setDetail(true); } else setSelected(i); }} className={i === selected ? 'project-row selected' : 'project-row'} aria-pressed={i === selected}><strong>{item.title}</strong><span>{item.category}</span></button>)}</div></div></div>;
}
function Gallery({ backRef, hardwareActivation }) {
  const [region, setRegion] = useState('All');
  const [selected, setSelected] = useState(null);
  const [photoIndex, setPhotoIndex] = useState(0);
  const [photoExpanded, setPhotoExpanded] = useState(false);
  const closePhoto = useCallback(() => setPhotoExpanded(false), []);
  useEffect(() => {
    backRef.current = () => { if (photoExpanded) setPhotoExpanded(false); else { setSelected(null); setPhotoIndex(0); } };
    return () => { backRef.current = null; };
  }, [backRef, photoExpanded]);
  const visible = places.filter(place => region === 'All' || place.region === region);
  const place = visible.find(item => item.id === selected);
  const photoCount = visible.reduce((total, item) => total + item.photos.length, 0);
  function selectPlace(id) { setSelected(id); setPhotoIndex(0); }
  function changeRegion(value) { setRegion(value); selectPlace(null); }
  function stepPhoto(direction) { setPhotoIndex(index => (index + direction + place.photos.length) % place.photos.length); }
  const mapTransform = place
    ? `translate(${50 - place.x * 3}%, ${50 - place.y * 3}%) scale(3)`
    : 'translate(0, 0) scale(1)';

  return <div className="gallery">
    <div className="filters"><b>REGION</b>{['All', ...new Set(places.map(p => p.region))].map(item => <button className={region === item ? 'on' : ''} key={item} onClick={() => changeRegion(item)} aria-pressed={region === item}>{item}</button>)}<span>{visible.length} places</span></div>
    <div className={`gallery-main ${place ? 'place-open' : ''}`}>
      <div className="map-panel">
        <div className="map">
          <img className="map-artwork" src={`${assets}map.svg`} alt="" style={{ transform: mapTransform }}/>
          {visible.map(item => {
            const x = place ? 50 + (item.x - place.x) * 3 : item.x;
            const y = place ? 50 + (item.y - place.y) * 3 : item.y;
            if (x < 0 || x > 100 || y < 0 || y > 100) return null;
            return <button key={item.id} className={`map-pin ${selected === item.id ? 'on' : ''}`} style={{ left: `${x}%`, top: `${y}%` }} onClick={() => selectPlace(item.id)} aria-label={`Show ${item.name}`} aria-pressed={selected === item.id} title={item.name}/>;
          })}
        </div>
        <strong>{place ? (place.name === place.country ? place.name : `${place.name}, ${place.country}`) : 'View my photos'}</strong>
        <p>{place ? `${place.photos.length} ${place.photos.length === 1 ? 'photo' : 'photos'}` : "Some photos of some places I've been/lived"}</p>
      </div>
      <div className={`gallery-content ${place ? 'showing-place' : ''}`}>{place ? <>
        <button className="text-button" onClick={() => selectPlace(null)}>‹ All places</button>
        <div className="photo-browser">
          <div className="photo-strip" aria-label={`${place.name} photos`}>{place.photos.map((photo, index) => <button key={photo} className={photoIndex === index ? 'selected' : ''} onClick={() => setPhotoIndex(index)} aria-label={`Show photo ${index + 1} of ${place.photos.length}`} aria-pressed={photoIndex === index}><img src={photo} alt="" loading="lazy"/></button>)}</div>
          <div className="photo-preview">
            <button className="photo-expand" onClick={() => setPhotoExpanded(hardwareActivation.current ? 'embedded' : 'modal')} aria-label={`Expand ${place.name} photo ${photoIndex + 1}`}><img className="selected-photo" src={place.photos[photoIndex]} alt={`${place.name}, photo ${photoIndex + 1} of ${place.photos.length}`}/><span>⤢</span></button>
            <div className="gallery-arrows"><button onClick={() => stepPhoto(-1)} disabled={place.photos.length < 2}>‹ Previous</button><span>{photoIndex + 1} / {place.photos.length}</span><button onClick={() => stepPhoto(1)} disabled={place.photos.length < 2}>Next ›</button></div>
          </div>
        </div>
      </> : <><strong>{region === 'All' ? 'All places' : region}</strong><div className="place-grid">{visible.map(item => <button key={item.id} onClick={() => selectPlace(item.id)}><img src={item.photos[0]} alt="" loading="lazy"/><span>{item.name} · {item.photos.length}</span></button>)}</div></>}</div>
    </div>
    {!place && <div className="gallery-status"><span>RANA-16 photo album</span><span>{photoCount} photos</span></div>}
    {photoExpanded && place && <PhotoViewer place={place} photoIndex={photoIndex} onClose={closePhoto} onStep={stepPhoto} embedded={photoExpanded === 'embedded'}/>}
  </div>;
}
function PhotoViewer({ place, photoIndex, onClose, onStep, embedded }) {
  const closeButton = useRef(null);
  useEffect(() => {
    const previousFocus = document.activeElement;
    if (!embedded) closeButton.current?.focus();
    function handleKey(event) {
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); onClose(); }
      if (event.key === 'Tab') {
        const controls = Array.from(document.querySelectorAll('.photo-modal button:not(:disabled)'));
        if (event.shiftKey && document.activeElement === controls[0]) { event.preventDefault(); controls.at(-1)?.focus(); }
        else if (!event.shiftKey && document.activeElement === controls.at(-1)) { event.preventDefault(); controls[0]?.focus(); }
      }
    }
    document.addEventListener('keydown', handleKey, true);
    return () => { document.removeEventListener('keydown', handleKey, true); if (!embedded) previousFocus?.focus(); };
  }, [onClose, embedded]);
  const viewer = <div className={embedded ? "resume-overlay embedded" : "resume-overlay"} onClick={event => { if (event.target === event.currentTarget) onClose(); }}><section className="resume-modal photo-modal" role="dialog" aria-modal={embedded ? undefined : true} aria-labelledby="photo-modal-title"><header><h2 id="photo-modal-title">{place.name} · {photoIndex + 1} / {place.photos.length}</h2><div className="resume-modal-actions"><button ref={closeButton} onClick={onClose} aria-label="Close photo viewer">×</button></div></header><div className="photo-modal-image"><img src={place.photos[photoIndex]} alt={`${place.name}, photo ${photoIndex + 1} of ${place.photos.length}`}/></div><footer><button onClick={() => onStep(-1)} disabled={place.photos.length < 2}>‹ Previous</button><span>{photoIndex + 1} / {place.photos.length}</span><button onClick={() => onStep(1)} disabled={place.photos.length < 2}>Next ›</button></footer></section></div>;
  return createPortal(viewer, embedded ? document.getElementById('device-html-screen') : document.body);
}
function ResumeViewer({ onClose, embedded }) {
  const closeButton = useRef(null);
  useEffect(() => {
    const previousFocus = document.activeElement;
    if (!embedded) closeButton.current?.focus();
    function handleKey(event) {
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); onClose(); }
      if (event.key === 'Tab') {
        const controls = Array.from(document.querySelectorAll('.resume-modal button, .resume-modal a[href], .resume-modal [tabindex="0"]'));
        if (event.shiftKey && document.activeElement === controls[0]) { event.preventDefault(); controls.at(-1)?.focus(); }
        else if (!event.shiftKey && document.activeElement === controls.at(-1)) { event.preventDefault(); controls[0]?.focus(); }
      }
    }
    document.addEventListener('keydown', handleKey, true);
    return () => { document.removeEventListener('keydown', handleKey, true); if (!embedded) previousFocus?.focus(); };
  }, [onClose, embedded]);
  const viewer = <div className={embedded ? "resume-overlay embedded" : "resume-overlay"} onClick={event => { if (event.target === event.currentTarget) onClose(); }}><section className="resume-modal" role="dialog" aria-modal={embedded ? undefined : true} aria-labelledby="resume-modal-title"><header><h2 id="resume-modal-title">Resume</h2><div className="resume-modal-actions"><a href={`${assets}resume.pdf`} download="Abdur-Rahman-Rana-Resume.pdf">↓ Download PDF</a><button ref={closeButton} onClick={onClose} aria-label="Close resume viewer">×</button></div></header><div className="resume-modal-scroll" data-control-scroll tabIndex={0} aria-label="Resume, scroll to read"><img src={`${assets}resume-preview.png`} alt="Abdur-Rahman Rana’s resume" /></div></section></div>;
  return embedded ? viewer : createPortal(viewer, document.body);
}
function Resume({ onExpand }) {
  return <div className="resume"><div className="resume-toolbar"><span>1 of 1</span><span>Fit width</span><button className="resume-expand" onClick={onExpand}>⤢ &nbsp;Expand</button><a className="resume-download" href={`${assets}resume.pdf`} download="Abdur-Rahman-Rana-Resume.pdf">↓ &nbsp;Download PDF</a></div><div className="resume-view" data-control-scroll tabIndex={0} aria-label="Resume preview, scroll to read"><img src={`${assets}resume-preview.png`} alt="Abdur-Rahman Rana’s resume" /></div><div className="gallery-status"><span>PDF document · 1 page</span><span>Scroll to read</span></div></div>;
}
export default function DevicePage() {
  const [page, setPage] = useState('about');
  const [brightness, setBrightness] = useState(0.5);
  const [sliderMode, setSliderMode] = useState('scroll');
  const [scrollInfo, setScrollInfo] = useState({ progress: 0, fraction: 1 });
  const scrollTarget = useRef(null);
  const [resumeExpanded, setResumeExpanded] = useState(false);
  const hardwareActivation = useRef(false);
  const galleryBack = useRef(null);
  const navigation = useRef(null);
  if (!navigation.current) navigation.current = createControlNavigation(
    () => document.querySelector('.resume-overlay.embedded .resume-modal') || document.getElementById('device-html-screen'),
    element => { hardwareActivation.current = true; try { element.click(); } finally { hardwareActivation.current = false; } },
  );
  const [transition, setTransition] = useState({ phase: 'idle', target: null });
  const [selected, setSelected] = useState(0);
  const [detail, setDetail] = useState(false);
  const [now, setNow] = useState(new Date());
  useEffect(() => { const timer = setInterval(() => setNow(new Date()), 30000); return () => clearInterval(timer); }, []);
  const closeResume = useCallback(() => setResumeExpanded(false), []);
  const time = useMemo(() => now.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }), [now]);
  function zoomOut() { const canvas = document.getElementById('canvas'); canvas?.focus(); canvas?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', code: 'Escape', bubbles: true })); canvas?.dispatchEvent(new KeyboardEvent('keyup', { key: 'Escape', code: 'Escape', bubbles: true })); }
  function navigate(next) {
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
      setPage(next);
      setDetail(false);
      setTransition({ phase: 'idle', target: null });
    } else if (next !== page || transition.phase !== 'idle') {
      // While the window is closing, the latest selection wins.
      setTransition({ phase: 'closing', target: next });
    } else {
      setDetail(false);
    }
  }
  useEffect(() => {
    const canvas = document.getElementById('canvas');
    function handleControl(event) {
      if (!event.detail.pressed) {
        if (event.detail.control === 'enter' && !event.detail.cancelled) { navigation.current.enter(); return; }
        if (event.detail.control === 'back' && !event.detail.cancelled) {
          if (resumeExpanded) closeResume();
          else if (page === 'projects' && detail) setDetail(false);
          else if (page === 'photos') galleryBack.current?.();
          return;
        }
        if (event.detail.control === 'slider' && sliderMode === 'scroll' && (!scrollTarget.current || scrollTarget.current.scrollHeight <= scrollTarget.current.clientHeight)) syncSlider(1);
        const socialLinks = { 'button-1': 'https://github.com/arrana16', 'button-2': 'https://x.com/durrana16', 'button-3': 'https://www.linkedin.com/in/abdur-rahman-rana-3b910928b/', 'button-4': 'mailto:abdurrahman.rana0216@gmail.com' };
        const link = socialLinks[event.detail.control];
        if (link && !event.detail.cancelled) { if (link.startsWith('mailto:')) window.location.href = link; else window.open(link, '_blank', 'noopener,noreferrer'); }
        return;
      }
      if (['up', 'down', 'left', 'right'].includes(event.detail.control)) { navigation.current.move(event.detail.control); return; }
      if (event.detail.control === 'toggle') { setSliderMode(mode => mode === 'scroll' ? 'brightness' : 'scroll'); return; }
      const destination = { l2: 'about', l1: 'projects', r1: 'resume', r2: 'photos' }[event.detail.control];
      if (destination) navigate(destination);
    }
    const handleSlider = event => {
      if (sliderMode === 'brightness') setBrightness(event.detail.value);
      else if (scrollTarget.current) {
        const target = scrollTarget.current;
        target.scrollTop = (1 - event.detail.value) * (target.scrollHeight - target.clientHeight);
      }
    };
    canvas?.addEventListener('rana-control', handleControl);
    canvas?.addEventListener('rana-slider', handleSlider);
    return () => { canvas?.removeEventListener('rana-control', handleControl); canvas?.removeEventListener('rana-slider', handleSlider); };
  });
  useEffect(() => { navigation.current.clear(); }, [page, detail, resumeExpanded]);
  function syncSlider(value) {
    document.getElementById('canvas')?.dispatchEvent(new CustomEvent('rana-set-slider', { detail: value }));
  }
  useEffect(() => {
    if (sliderMode === 'brightness') syncSlider(brightness);
    else syncSlider(1 - scrollInfo.progress);
  }, [sliderMode, page, detail]);

  useEffect(() => {
    const root = document.querySelector(resumeExpanded === 'embedded' ? '.resume-overlay.embedded' : '.window-content');
    if (!root) return;
    const selectors = { projects: detail ? '.article-scroll' : '.project-list', resume: resumeExpanded === 'embedded' ? '.resume-modal-scroll' : '.resume-view', photos: '.gallery-content.showing-place .photo-strip, .gallery-content:not(.showing-place)' };
    let target;
    const observer = new ResizeObserver(update);
    function update() {
      const next = selectors[page] ? root.querySelector(selectors[page]) : null;
      if (next !== target) {
        target?.removeEventListener('scroll', update);
        observer.disconnect();
        target = next;
        scrollTarget.current = target;
        if (target) { target.addEventListener('scroll', update, { passive: true }); observer.observe(target); if (target.firstElementChild) observer.observe(target.firstElementChild); }
      }
      const range = target ? Math.max(0, target.scrollHeight - target.clientHeight) : 0;
      const progress = range ? Math.max(0, Math.min(1, target.scrollTop / range)) : 0;
      const fraction = range ? target.clientHeight / target.scrollHeight : 1;
      setScrollInfo(previous => (previous.fraction === 1) === (fraction === 1) && Math.abs(previous.progress - progress) < 0.001 && Math.abs(previous.fraction - fraction) < 0.001 ? previous : { progress, fraction });
      if (sliderMode === 'scroll') syncSlider(1 - progress);
    }
    const mutations = new MutationObserver(update);
    mutations.observe(root, { childList: true, subtree: true, characterData: true });
    update();
    return () => { mutations.disconnect(); observer.disconnect(); target?.removeEventListener('scroll', update); scrollTarget.current = null; };
  }, [page, detail, sliderMode, resumeExpanded]);

  function finishTransition(event) {
    if (event.target !== event.currentTarget) return;
    if (transition.phase === 'closing') {
      setPage(transition.target);
      setDetail(false);
      setTransition({ phase: 'opening', target: null });
    } else if (transition.phase === 'opening') {
      setTransition({ phase: 'idle', target: null });
    }
  }
  return <><div id="device-html-screen" className="device-html-screen" aria-label="RANA-16 personal desktop" onKeyDown={e => { if (e.key === 'Escape') { e.stopPropagation(); zoomOut(); } }}><div className="desktop" style={{ filter: `brightness(${0.7 + brightness * 0.6})` }}><header className="desktop-menu"><b>RANA—16</b><button className="mobile-zoom-out" onClick={zoomOut}>‹ Device</button><div className="menu-right"><a href="https://github.com/arrana16" target="_blank" rel="noreferrer" aria-label="GitHub"><img src={`${assets}github.svg`} alt=""/></a><a href="https://x.com/durrana16" target="_blank" rel="noreferrer" aria-label="X"><img src={`${assets}x.svg`} alt=""/></a><a href="https://www.linkedin.com/in/abdur-rahman-rana-3b910928b/" target="_blank" rel="noreferrer" aria-label="LinkedIn"><img src={`${assets}linkedin.svg`} alt=""/></a><a href="mailto:abdurrahman.rana0216@gmail.com" aria-label="Email"><svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><rect x="1.5" y="3" width="13" height="10" rx="1.5"/><path d="m2 4 6 4.5L14 4"/></svg></a><span>{time}</span><span className="battery" aria-label="Battery"/></div></header><main className={`app-window ${transition.phase}`} onAnimationEnd={finishTransition} aria-busy={transition.phase !== 'idle'}><div className="titlebar">{page === 'projects' && detail && <button className="small-button title-back" onClick={() => setDetail(false)}>‹ &nbsp;Projects</button>}{page === 'about' ? 'About' : page === 'projects' ? detail ? projects[selected]?.title : 'Projects' : page === 'resume' ? 'Resume.pdf — Preview' : 'Photos — Atlas'}</div><div className="window-content">{page === 'about' ? <About/> : page === 'projects' ? <Projects {...{ selected, setSelected, detail, setDetail }}/> : page === 'resume' ? <Resume onExpand={() => setResumeExpanded(hardwareActivation.current ? 'embedded' : 'modal')}/> : <Gallery backRef={galleryBack} hardwareActivation={hardwareActivation}/>}</div></main><nav className="dock" aria-label="Desktop pages">{[['about','ABOUT'],['projects','PROJECTS'],['resume','RESUME'],['photos','PHOTOS']].map(([id,label]) => <button key={id} className={page === id ? 'active' : ''} aria-current={page === id ? 'page' : undefined} onClick={() => navigate(id)}>{label}</button>)}</nav></div>{resumeExpanded && <ResumeViewer onClose={closeResume} embedded={resumeExpanded === 'embedded'}/>}</div><div id="device-side-indicator" className="device-side-indicator" role="status" aria-label={sliderMode === 'scroll' ? (scrollInfo.fraction === 1 ? 'Slider controls scrolling, page fully visible' : `Slider controls scrolling, ${Math.round(scrollInfo.progress * 100)} percent`) : `Slider controls brightness, ${Math.round(brightness * 100)} percent`}><div className={`side-track ${sliderMode}`}>
    {Array.from({ length: 24 }, (_, index) => {
      const span = Math.max(2, Math.min(23, Math.round(scrollInfo.fraction * 24)));
      const start = Math.round(scrollInfo.progress * (24 - span));
      const lit = sliderMode === 'scroll' ? scrollInfo.fraction < 1 && index >= start && index < start + span : index >= 24 - Math.round(brightness * 24);
      return <i key={index} className={lit ? 'lit' : ''}/>;
    })}
  </div><div className="side-mode">{sliderMode === 'scroll' ? <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3v18M8 7l4-4 4 4M8 17l4 4 4-4"/></svg> : <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M19.1 4.9 17 7M7 17l-2.1 2.1"/></svg>}</div></div><div id="control-navigation-status" className="control-navigation-status" role="status" aria-live="polite"/><div id="device-button-labels" className="device-button-labels" aria-hidden="true">{['GitHub', 'Twitter', 'LinkedIn', 'Email'].map(label => <span key={label}><b>{label}</b></span>)}</div></>;
}
