import { marked } from '/marked.js';
import DOMPurify from '/purify.js';
const $ = selector => document.querySelector(selector);
const form = $('#form'), list = $('#list'), status = $('#status');
let projects = [], current = null, dirty = false;
const fields = ['title', 'description', 'category', 'repository', 'image'];
function message(text, error = false) { status.textContent = text; status.classList.toggle('error', error); }
function renderList() {
  list.replaceChildren(); const query = $('#search').value.toLowerCase();
  const filtered = projects.filter(p => `${p.name} ${p.metadata.title || ''} ${p.metadata.category || ''}`.toLowerCase().includes(query));
  $('#count').textContent = projects.length;
  for (const p of filtered) { const button = document.createElement('button'); button.type = 'button'; button.className = `project ${current?.name === p.name ? 'active' : ''}`; const title = document.createElement('strong'); title.textContent = p.metadata.title || p.name; const sub = document.createElement('span'); sub.textContent = p.metadata.category || p.name; button.append(title, sub); button.onclick = () => select(p); list.append(button); }
  if (!filtered.length) { const p = document.createElement('p'); p.className = 'no-results'; p.textContent = 'No projects found.'; list.append(p); }
}
function canLeave() { return !dirty || confirm('Discard your unsaved changes?'); }
function preview() { $('#preview').innerHTML = DOMPurify.sanitize(marked.parse(form.elements.body.value)); }
function select(p) {
  if (!canLeave()) return;
  current = p; dirty = false; form.hidden = false; $('#empty').hidden = true;
  form.elements.name.value = p.name; form.elements.name.readOnly = !!p.version;
  fields.forEach(key => form.elements[key].value = p.metadata[key] ?? ''); form.elements.body.value = p.body;
  $('#form-title').textContent = p.version ? 'Edit project' : 'New project'; $('#delete').hidden = !p.version;
  message('Changes are saved to your project files.'); preview(); renderList();
}
$('#new').onclick = () => select({ name: '', metadata: {}, body: '', version: null });
$('#search').oninput = renderList;
form.oninput = () => { dirty = true; message('Unsaved changes'); preview(); };
window.addEventListener('beforeunload', e => { if (dirty) e.preventDefault(); });
async function request(method, data) { const response = await fetch('/api/projects', { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(data) }); const result = await response.json(); if (!response.ok) throw new Error(result.error); return result; }
form.onsubmit = async e => {
  e.preventDefault(); const data = { name: form.elements.name.value, version: current.version, metadata: Object.fromEntries(fields.map(key => [key, form.elements[key].value])), body: form.elements.body.value };
  try { const saved = await request('PUT', data); projects = projects.filter(p => p.name !== saved.name); projects.push(saved); projects.sort((a,b) => a.name.localeCompare(b.name)); current = saved; dirty = false; form.elements.name.readOnly = true; $('#delete').hidden = false; $('#form-title').textContent = 'Edit project'; message('Saved to src/projects/' + saved.name); renderList(); } catch (error) { message(error.message, true); }
};
$('#delete').onclick = async () => { if (!confirm(`Delete ${current.name}? This removes the project file.`)) return; try { await request('DELETE', { name: current.name, version: current.version }); projects = projects.filter(p => p.name !== current.name); current = null; dirty = false; form.hidden = true; $('#empty').hidden = false; renderList(); } catch (error) { message(error.message, true); } };
try { const response = await fetch('/api/projects'); if (!response.ok) throw new Error((await response.json()).error); projects = await response.json(); renderList(); } catch (error) { $('#empty').textContent = `Could not load projects: ${error.message}`; }
