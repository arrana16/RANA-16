import http from 'node:http';
import { readFile, readdir, writeFile, unlink, mkdir } from 'node:fs/promises';
import { createHash, randomUUID } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import { parseDocument } from 'yaml';

const root = path.dirname(fileURLToPath(import.meta.url));
const projects = path.resolve(root, '../src/projects');
await mkdir(projects, { recursive: true });
let port = Number(process.env.EDITOR_PORT || 4174);
const startingPort = port;
const version = text => createHash('sha256').update(text).digest('hex');
const valid = name => typeof name === 'string' && /^[A-Za-z0-9][A-Za-z0-9._-]*\.md$/.test(name);
function parse(source) {
  const match = source.match(/^---\s*\n([\s\S]*?)\n---\s*\n?([\s\S]*)$/);
  if (!match) throw new Error('Missing YAML front matter');
  const doc = parseDocument(match[1]);
  if (doc.errors.length || !doc.contents || doc.contents.type === 'SEQ') throw new Error('Invalid YAML front matter');
  return { doc, body: match[2] };
}
async function load(name) {
  const source = await readFile(path.join(projects, name), 'utf8');
  const { doc, body } = parse(source);
  return { name, metadata: doc.toJS(), body, version: version(source) };
}
function send(res, status, data) { res.writeHead(status, { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' }); res.end(JSON.stringify(data)); }
const server = http.createServer(async (req, res) => {
  try {
    const url = new URL(req.url, `http://localhost:${port}`);
    if (url.pathname === '/api/images' && req.method === 'POST') {
      if (req.headers.origin !== `http://localhost:${port}`) return send(res, 403, { error: 'Invalid origin' });
      const extensions = { 'image/png': 'png', 'image/jpeg': 'jpg', 'image/gif': 'gif', 'image/webp': 'webp' };
      const extension = extensions[req.headers['content-type']];
      if (!extension) return send(res, 400, { error: 'Choose a PNG, JPEG, GIF, or WebP image.' });
      const chunks = []; let size = 0;
      for await (const chunk of req) { size += chunk.length; if (size > 10 * 1024 * 1024) return send(res, 413, { error: 'Images must be 10 MB or smaller.' }); chunks.push(chunk); }
      if (!size) return send(res, 400, { error: 'The image is empty.' });
      const directory = path.resolve(root, '../public/assets/projects');
      await mkdir(directory, { recursive: true });
      const filename = `${randomUUID()}.${extension}`;
      await writeFile(path.join(directory, filename), Buffer.concat(chunks), { flag: 'wx' });
      return send(res, 201, { url: `/assets/projects/${filename}` });
    }
    if (url.pathname === '/api/projects' && req.method === 'GET') {
      const names = (await readdir(projects)).filter(valid).sort();
      return send(res, 200, await Promise.all(names.map(load)));
    }
    if (url.pathname === '/api/projects' && ['PUT', 'DELETE'].includes(req.method)) {
      if (req.headers.origin !== `http://localhost:${port}`) return send(res, 403, { error: 'Invalid origin' });
      let raw = ''; for await (const chunk of req) { raw += chunk; if (raw.length > 2_000_000) throw new Error('Request too large'); }
      const data = JSON.parse(raw);
      if (!valid(data.name)) return send(res, 400, { error: 'Use a filename containing letters, numbers, dots, hyphens or underscores, ending in .md.' });
      const file = path.join(projects, data.name);
      let source; try { source = await readFile(file, 'utf8'); } catch (error) { if (error.code !== 'ENOENT') throw error; }
      if (data.version ? !source || version(source) !== data.version : source !== undefined) return send(res, 409, { error: 'This file has changed or already exists. Reload the editor before saving.' });
      if (req.method === 'DELETE') {
        if (!data.version) return send(res, 400, { error: 'A saved project is required.' });
        await unlink(file); return send(res, 200, { ok: true });
      }
      if (typeof data.body !== 'string' || !data.metadata || typeof data.metadata !== 'object' || !String(data.metadata.title || '').trim()) return send(res, 400, { error: 'A title and writeup are required.' });
      const doc = source ? parse(source).doc : parseDocument('{}');
      for (const key of ['title', 'description', 'category', 'repository', 'image']) {
        const value = data.metadata[key];
        if (typeof value === 'string' && value.trim()) doc.set(key, value);
        else doc.delete(key);
      }
      await writeFile(file, `---\n${doc.toString()}---\n\n${data.body}` , { flag: source === undefined ? 'wx' : 'w' });
      return send(res, 200, await load(data.name));
    }
    if (req.method === 'GET' && url.pathname.startsWith('/assets/')) {
      const asset = path.resolve(root, '../public', '.' + decodeURIComponent(url.pathname));
      const assetsRoot = path.resolve(root, '../public/assets') + path.sep;
      if (!asset.startsWith(assetsRoot)) return send(res, 404, { error: 'Not found' });
      const types = { '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.gif': 'image/gif', '.webp': 'image/webp', '.svg': 'image/svg+xml' };
      const type = types[path.extname(asset).toLowerCase()];
      if (!type) return send(res, 404, { error: 'Not found' });
      res.writeHead(200, { 'Content-Type': type }); return res.end(await readFile(asset));
    }
    const files = { '/': ['index.html', 'text/html'], '/app.js': ['app.js', 'text/javascript'], '/style.css': ['style.css', 'text/css'], '/marked.js': ['../node_modules/marked/lib/marked.esm.js', 'text/javascript'], '/purify.js': ['../node_modules/dompurify/dist/purify.es.mjs', 'text/javascript'] };
    if (req.method === 'GET' && files[url.pathname]) { const [file, type] = files[url.pathname]; res.writeHead(200, { 'Content-Type': `${type}; charset=utf-8`, 'Cache-Control': 'no-store' }); return res.end(await readFile(path.resolve(root, file))); }
    send(res, 404, { error: 'Not found' });
  } catch (error) { send(res, 500, { error: error.message }); }
});
server.on('error', error => {
  if (error.code === 'EADDRINUSE' && port < startingPort + 20 && port < 65535) {
    console.log(`Port ${port} is in use; trying ${port + 1}.`);
    server.listen(++port, '127.0.0.1');
  } else {
    console.error(`Could not start project editor: ${error.message}`);
    process.exitCode = 1;
  }
});
server.on('listening', () => console.log(`Project editor: http://localhost:${port}`));
server.listen(port, '127.0.0.1');
