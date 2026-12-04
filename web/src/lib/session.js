// Access token lives here and only here: memory, never localStorage (UI-LAYOUT §3.10).
import { reactive } from 'vue';

export const session = reactive({
  token: null,
  user: null,
  ready: false
});

export function setSession(token, user) {
  session.token = token;
  session.user = user || null;
}

export function clearSession() {
  session.token = null;
  session.user = null;
}

export function can(role) {
  if (!session.user) return false;
  if (session.user.role === 'ADMIN') return true;
  return role.includes(session.user.role);
}

export function isAdmin() {
  return session.user?.role === 'ADMIN';
}
