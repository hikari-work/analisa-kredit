// One toast at a time is enough for this app.
import { reactive } from 'vue';

export const toast = reactive({ message: '', kind: '', visible: false });

let timer = null;

export function showToast(message, kind = 'ok', ms = 3500) {
  toast.message = message;
  toast.kind = kind;
  toast.visible = true;
  clearTimeout(timer);
  timer = setTimeout(() => {
    toast.visible = false;
  }, ms);
}

export function showError(err) {
  const msg =
    err && err.fields && Object.keys(err.fields).length
      ? Object.entries(err.fields)
          .map(([k, v]) => `${k}: ${v}`)
          .join(', ')
      : (err && err.message) || 'Terjadi kesalahan.';
  showToast(msg, 'error', 6000);
}
