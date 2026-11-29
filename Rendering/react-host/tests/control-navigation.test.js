import test from 'node:test';
import assert from 'node:assert/strict';
import { createControlNavigation } from '../src/control-navigation.js';

globalThis.getComputedStyle = () => ({ visibility: 'visible' });
globalThis.document = { getElementById: () => null };

function element(name, x, y, width = 80, height = 20) {
  const attributes = new Map();
  return {
    name, textContent: name, children: [], parent: null, scrollTop: 0, clientHeight: height,
    getBoundingClientRect: () => ({ left: x, top: y, right: x + width, bottom: y + height, width, height }),
    setAttribute(key, value) { attributes.set(key, value); },
    removeAttribute(key) { attributes.delete(key); },
    hasAttribute(key) { return attributes.has(key); },
    getAttribute(key) { return attributes.get(key) ?? null; },
    contains(other) { return other === this || this.children.some(child => child.contains(other)); },
    closest() { return this.pane || null; },
    querySelectorAll() { return this.children.flatMap(child => [child, ...child.querySelectorAll()]); },
  };
}
function rootWith(...children) {
  const root = element('root', 0, 0, 500, 400);
  root.children = children;
  root.querySelector = selector => selector === '.dock button.active' ? children.find(child => child.name === 'About') : null;
  return root;
}

test('directional movement selects controls and enter activates the selection', () => {
  const about = element('About', 20, 300);
  const projects = element('Projects', 110, 300);
  const project = element('Project', 110, 180);
  const root = rootWith(about, projects, project);
  let activated;
  const navigation = createControlNavigation(() => root, item => { activated = item.name; });
  navigation.move('right');
  assert.ok(projects.hasAttribute('data-control-selected'));
  navigation.enter();
  assert.equal(activated, 'Projects');
  navigation.move('up');
  assert.ok(project.hasAttribute('data-control-selected'));
  assert.ok(!projects.hasAttribute('data-control-selected'));
});

test('entering a reading area reaches its links without activating them', () => {
  const about = element('About', 20, 300);
  const article = element('Article', 20, 100, 200, 150);
  article.setAttribute('data-control-scroll', '');
  const link = element('Article link', 140, 110);
  article.children = [link];
  const root = rootWith(about, article);
  let activated;
  const navigation = createControlNavigation(() => root, item => { activated = item.name; });
  navigation.move('up');
  assert.ok(article.hasAttribute('data-control-selected'));
  navigation.enter();
  assert.ok(link.hasAttribute('data-control-selected'));
  assert.equal(activated, undefined);
  navigation.enter();
  assert.equal(activated, 'Article link');
});

test('up from a small action reaches the wide photo above it', () => {
  const about = element('About', 180, 300);
  const next = element('Next', 220, 250);
  const photo = element('Expand photo', 100, 130, 200, 110);
  const email = element('Email', 230, 40);
  const root = rootWith(about, next, photo, email);
  const navigation = createControlNavigation(() => root, () => {});
  navigation.move('up');
  assert.ok(next.hasAttribute('data-control-selected'));
  navigation.move('up');
  assert.ok(photo.hasAttribute('data-control-selected'));
});
