import { marked } from '/marked.js';
import DOMPurify from '/purify.js';
const $ = selector => document.querySelector(selector);
const form = $('#form'), list = $('#list'), status = $('#status');
let projects = [], current = null, dirty = false, uploading = false;
const fields = ['title', 'description', 'category', 'repository', 'image'];
function message(text, error = false) { status.textContent = text; status.classList.toggle('error', error); }
function renderList() {
  list.replaceChildren(); const query = $('#search').value.toLowerCase();
  const filtered = projects.filter(p => `${p.name} ${p.metadata.title || ''} ${p.metadata.category || ''}`.toLowerCase().includes(query));
  $('#count').textContent = projects.length;
  for (const p of filtered) { const button = document.createElement('button'); button.type = 'button'; button.className = `project ${current?.name === p.name ? 'active' : ''}`; const title = document.createElement('strong'); title.textContent = p.metadata.title || p.name; const sub = document.createElement('span'); sub.textContent = p.metadata.category || p.name; button.append(title, sub); button.onclick = () => select(p); list.append(button); }
  if (!filtered.length) { const p = document.createElement('p'); p.className = 'no-results'; p.textContent = 'No projects found.'; list.append(p); }
}
function canLeave() { return !uploading && (!dirty || confirm('Discard your unsaved changes?')); }
function preview() { $('#preview').innerHTML = DOMPurify.sanitize(marked.parse(form.elements.body.value)); }
function select(p) {
  if (!canLeave()) return;
  current = p; dirty = false; form.hidden = false; $('#empty').hidden = true;
  form.elements.name.value = p.name; form.elements.name.readOnly = !!p.version;
  fields.forEach(key => form.elements[key].value = p.metadata[key] ?? ''); form.elements.body.value = p.body;
  $('#form-title').textContent = p.version ? 'Edit project' : 'New project'; $('#delete').hidden = !p.version;
  message('Changes are saved to your project files.'); preview(); renderList();
}
function changed() { dirty = true; message('Unsaved changes'); preview(); }
function wrapSelection(marker) {
  if (uploading) return;
  const input = form.elements.body;
  const start = input.selectionStart, end = input.selectionEnd;
  const selected = input.value.slice(start, end) || 'text';
  input.setRangeText(marker + selected + marker, start, end, 'select');
  input.focus(); input.setSelectionRange(start + marker.length, start + marker.length + selected.length);
  changed();
}
$('#bold').onclick = () => wrapSelection('**');
$('#italic').onclick = () => wrapSelection('*');
let imageSelection;
$('#cover-upload').onclick = () => { if (!uploading) $('#cover-file').click(); };
$('#writeup-upload').onclick = () => {
  if (uploading) return;
  const input = form.elements.body;
  imageSelection = [input.selectionStart, input.selectionEnd];
  $('#writeup-file').click();
};
async function uploadImage(file, target, selection) {
  if (!file || uploading) return;
  if (file.size > 10 * 1024 * 1024) { message('Images must be 10 MB or smaller.', true); return; }
  uploading = true; form.elements.body.readOnly = true; message('Uploading image…');
  try {
    const response = await fetch('/api/images', { method: 'POST', headers: { 'Content-Type': file.type }, body: file });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error);
    if (target === 'cover') form.elements.image.value = result.url;
    else {
      const body = form.elements.body;
      const alt = file.name.replace(/\.[^.]+$/, '').replace(/[\[\]\\]/g, ' ').trim() || 'Project image';
      body.setRangeText(`![${alt}](${result.url})`, ...selection, 'end');
      body.focus();
    }
    changed();
    message('Image added. Save the project to keep this change.');
  } catch (error) { message(error.message, true); }
  finally { uploading = false; form.elements.body.readOnly = false; }
}
$('#cover-file').onchange = event => { const file = event.target.files[0]; event.target.value = ''; uploadImage(file, 'cover'); };
$('#writeup-file').onchange = event => { const file = event.target.files[0]; event.target.value = ''; uploadImage(file, 'writeup', imageSelection); };

// Prevent a dropped file outside a drop zone from navigating away from the editor.
window.addEventListener('dragover', event => { if (event.dataTransfer.types.includes('Files')) event.preventDefault(); });
window.addEventListener('drop', event => { if (event.dataTransfer.types.includes('Files')) event.preventDefault(); });
for (const [zone, target] of [[$('#cover-drop'), 'cover'], [$('#writeup-drop'), 'writeup']]) {
  let dragDepth = 0;
  zone.addEventListener('dragenter', event => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    dragDepth++;
    zone.classList.add('dragging');
  });
  zone.addEventListener('dragover', event => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = uploading ? 'none' : 'copy';
  });
  zone.addEventListener('dragleave', event => {
    if (!event.dataTransfer.types.includes('Files')) return;
    if (--dragDepth <= 0) { dragDepth = 0; zone.classList.remove('dragging'); }
  });
  zone.addEventListener('drop', event => {
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    dragDepth = 0;
    zone.classList.remove('dragging');
    if (uploading) { message('Wait for the image to finish uploading.', true); return; }
    if (event.dataTransfer.files.length !== 1) { message('Drop one image at a time.', true); return; }
    const body = form.elements.body;
    uploadImage(event.dataTransfer.files[0], target, [body.selectionStart, body.selectionEnd]);
  });
}
$('#new').onclick = () => select({ name: '', metadata: {}, body: '', version: null });
$('#search').oninput = renderList;
form.oninput = changed;
window.addEventListener('beforeunload', e => { if (dirty) e.preventDefault(); });
async function request(method, data) { const response = await fetch('/api/projects', { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) }); const result = await response.json(); if (!response.ok) throw new Error(result.error); return result; }
form.onsubmit = async e => {
  e.preventDefault(); if (uploading) { message('Wait for the image to finish uploading.', true); return; } const data = { name: form.elements.name.value, version: current.version, metadata: Object.fromEntries(fields.map(key => [key, form.elements[key].value])), body: form.elements.body.value };
  try { const saved = await request('PUT', data); projects = projects.filter(p => p.name !== saved.name); projects.push(saved); projects.sort((a,b) => a.name.localeCompare(b.name)); current = saved; dirty = false; form.elements.name.readOnly = true; $('#delete').hidden = false; $('#form-title').textContent = 'Edit project'; message('Saved to src/projects/' + saved.name); renderList(); } catch (error) { message(error.message, true); }
};
$('#delete').onclick = async () => { if (uploading) return; if (!confirm(`Delete ${current.name}? This removes the project file.`)) return; try { await request('DELETE', { name: current.name, version: current.version }); projects = projects.filter(p => p.name !== current.name); current = null; dirty = false; form.hidden = true; $('#empty').hidden = false; renderList(); } catch (error) { message(error.message, true); } };
try { const response = await fetch('/api/projects'); if (!response.ok) throw new Error((await response.json()).error); projects = await response.json(); renderList(); } catch (error) { $('#empty').textContent = `Could not load projects: ${error.message}`; }
