// Keep a visual selection without moving DOM focus away from the renderer's
// canvas: the canvas must receive the physical button's release event.
const CONTROL_SELECTOR = 'button:not(:disabled), a[href], [data-control-scroll]';
const DIRECTIONS = { up: [0, -1], down: [0, 1], left: [-1, 0], right: [1, 0] };

export function createControlNavigation(getRoot, activate) {
  let current = null;

  function candidates(root) {
    return [...root.querySelectorAll(CONTROL_SELECTOR)].filter(element => {
      const rect = element.getBoundingClientRect();
      return rect.width > 0 && rect.height > 0 && getComputedStyle(element).visibility === 'visible';
    });
  }

  function select(element) {
    current?.removeAttribute('data-control-selected');
    current = element;
    if (!element) return;
    element.setAttribute('data-control-selected', '');
    const status = document.getElementById('control-navigation-status');
    if (status) status.textContent = element.getAttribute('aria-label') || element.textContent.trim().replace(/\s+/g, ' ');
    // Scroll only the relevant content pane, never the surrounding document.
    const pane = element.closest('.project-list, .article-scroll, .photo-strip, .gallery-content, .resume-view, .resume-modal-scroll');
    if (pane && pane !== element) {
      const bounds = pane.getBoundingClientRect();
      const rect = element.getBoundingClientRect();
      const scale = bounds.height / pane.clientHeight || 1;
      if (rect.top < bounds.top) pane.scrollTop -= (bounds.top - rect.top) / scale;
      else if (rect.bottom > bounds.bottom) pane.scrollTop += (rect.bottom - bounds.bottom) / scale;
    }
  }

  function ensureCurrent(root, options) {
    if (!current || !root.contains(current) || !options.includes(current)) {
      select(root.querySelector('.dock button.active') || options[0]);
    }
    return current;
  }

  return {
    clear() { select(null); },
    move(direction) {
      const root = getRoot();
      if (!root) return;
      const options = candidates(root);
      const selected = ensureCurrent(root, options);
      if (!selected) return;
      if (selected.hasAttribute('data-control-scroll') && (direction === 'up' || direction === 'down')) {
        const before = selected.scrollTop;
        selected.scrollTop += direction === 'down' ? selected.clientHeight * 0.7 : -selected.clientHeight * 0.7;
        if (selected.scrollTop !== before) return;
      }
      const rect = selected.getBoundingClientRect();
      const x = (rect.left + rect.right) / 2;
      const y = (rect.top + rect.bottom) / 2;
      const [dx, dy] = DIRECTIONS[direction];
      let best = null;
      let bestScore = Infinity;
      for (const option of options) {
        if (option === selected || option.contains(selected) || (selected.contains(option) && !selected.hasAttribute('data-control-scroll'))) continue;
        const next = option.getBoundingClientRect();
        const pane = option.closest('.project-list, .article-scroll, .photo-strip, .gallery-content, .resume-view, .resume-modal-scroll');
        if (pane && !pane.contains(selected)) {
          const bounds = pane.getBoundingClientRect();
          if (next.bottom <= bounds.top || next.top >= bounds.bottom) continue;
        }
        const deltaX = (next.left + next.right) / 2 - x;
        const deltaY = (next.top + next.bottom) / 2 - y;
        const forward = deltaX * dx + deltaY * dy;
        if (forward <= 1) continue;
        // Use distance to the target's edge on the cross-axis, so a wide
        // photo preview above a small button is treated as directly above it.
        const sideways = dy !== 0
          ? Math.max(next.left - x, 0, x - next.right)
          : Math.max(next.top - y, 0, y - next.bottom);
        // Favour targets in the intended direction, while still allowing turns.
        const score = forward + sideways * 2.5 + sideways * sideways / forward;
        if (score < bestScore) { best = option; bestScore = score; }
      }
      if (best) select(best);
    },
    enter() {
      const root = getRoot();
      if (!root) return;
      const selected = ensureCurrent(root, candidates(root));
      if (!selected) return;
      if (selected.hasAttribute('data-control-scroll')) {
        const firstChild = candidates(selected)[0];
        if (firstChild) select(firstChild);
        return;
      }
      activate(selected);
    },
  };
}
