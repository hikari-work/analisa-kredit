// Minimal history router: pattern("/debitur/:cif"), params, navigate, link click capture.
import { reactive } from 'vue';

export const route = reactive({ path: location.pathname, query: location.search });

const listeners = new Set();

export function onRoute(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

function emit() {
  route.path = location.pathname;
  route.query = location.search;
  for (const fn of listeners) fn(route);
}

export function navigate(to, { replace = false } = {}) {
  if (replace) history.replaceState(null, '', to);
  else history.pushState(null, '', to);
  emit();
}

window.addEventListener('popstate', emit);

export function installLinkCapture() {
  document.addEventListener('click', (e) => {
    const a = e.target.closest('a[data-link]');
    if (!a) return;
    if (e.metaKey || e.ctrlKey || e.shiftKey || e.button !== 0) return;
    e.preventDefault();
    navigate(a.getAttribute('href'));
  });
}

export function match(pattern, path = route.path) {
  const pp = pattern.split('/').filter(Boolean);
  const sp = path.split('/').filter(Boolean);
  if (pp.length !== sp.length) return null;
  const params = {};
  for (let i = 0; i < pp.length; i++) {
    if (pp[i].startsWith(':')) params[pp[i].slice(1)] = decodeURIComponent(sp[i]);
    else if (pp[i] !== sp[i]) return null;
  }
  return params;
}

export function query() {
  return Object.fromEntries(new URLSearchParams(route.query));
}
