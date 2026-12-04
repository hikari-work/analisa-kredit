import { titleCase } from './format.js';

function apply(el) {
  const before = el.value;
  const after = titleCase(before);
  if (after === before) return false;

  const caret = el.selectionStart ?? before.length;
  el.value = after;
  if (after.length === before.length && typeof el.setSelectionRange === 'function') {
    el.setSelectionRange(caret, caret);
  }
  return true;
}

const titlecase = {
  mounted(el) {
    el.__titlecase = () => {
      if (apply(el)) el.dispatchEvent(new Event('input', { bubbles: true }));
    };
    el.addEventListener('input', el.__titlecase);
  },
  unmounted(el) {
    el.removeEventListener('input', el.__titlecase);
    delete el.__titlecase;
  }
};

export default titlecase;
