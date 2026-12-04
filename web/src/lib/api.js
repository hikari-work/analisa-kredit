import { session, setSession, clearSession } from './session.js';

const BASE = '/api/v1';

function csrf() {
  const m = document.cookie.match(/(?:^|;\s*)bsy_csrf=([^;]+)/);
  return m ? decodeURIComponent(m[1]) : '';
}

let refreshing = null;

async function doRefresh() {
  const res = await fetch(`${BASE}/auth/refresh`, {
    method: 'POST',
    credentials: 'include',
    headers: { 'X-CSRF-Token': csrf() }
  });
  if (!res.ok) throw new Error('refresh failed');
  const data = await res.json();
  setSession(data.access_token, data.pengguna);
  return data.access_token;
}

export function refresh() {
  if (!refreshing) {
    refreshing = doRefresh().finally(() => {
      refreshing = null;
    });
  }
  return refreshing;
}

export class ApiError extends Error {
  constructor(status, code, message, fields) {
    super(message || code);
    this.status = status;
    this.code = code;
    this.fields = fields || {};
  }
}

async function parse(res) {
  if (res.status === 204) return null;
  const type = res.headers.get('content-type') || '';
  if (!type.includes('application/json')) {
    if (!res.ok) throw new ApiError(res.status, 'INTERNAL', 'Terjadi kesalahan server.');
    return res;
  }
  const data = await res.json();
  if (!res.ok) {
    const e = data.error || {};
    throw new ApiError(res.status, e.code, e.message, e.fields);
  }
  return data;
}

export async function request(path, { method = 'GET', body, retry = true, raw = false } = {}) {
  const headers = {};
  if (session.token) headers.Authorization = `Bearer ${session.token}`;
  let payload;
  if (body instanceof FormData) {
    payload = body;
  } else if (body !== undefined) {
    headers['Content-Type'] = 'application/json';
    payload = JSON.stringify(body);
  }
  const res = await fetch(BASE + path, {
    method,
    headers,
    body: payload,
    credentials: 'include',
    cache: method === 'GET' && path.startsWith('/ref/') ? 'no-store' : 'default'
  });

  if (res.status === 401 && retry && path !== '/auth/refresh') {
    try {
      await refresh();
    } catch {
      clearSession();
      throw new ApiError(401, 'UNAUTHORIZED', 'Sesi berakhir. Silakan login kembali.');
    }
    return request(path, { method, body, retry: false, raw });
  }
  if (raw) {
    if (!res.ok) await parse(res);
    return res;
  }
  return parse(res);
}

export const api = {
  get: (p, opts) => request(p, { ...opts }),
  post: (p, body, opts) => request(p, { ...opts, method: 'POST', body }),
  put: (p, body, opts) => request(p, { ...opts, method: 'PUT', body }),
  patch: (p, body, opts) => request(p, { ...opts, method: 'PATCH', body }),
  del: (p, opts) => request(p, { ...opts, method: 'DELETE' }),
  raw: (p, opts) => request(p, { ...opts, raw: true })
};

export async function login(username, password) {
  const data = await request('/auth/login', {
    method: 'POST',
    body: { username, password },
    retry: false
  });
  setSession(data.access_token, data.pengguna);
  return data;
}

export async function logout() {
  try {
    await fetch(`${BASE}/auth/logout`, {
      method: 'POST',
      credentials: 'include',
      headers: { 'X-CSRF-Token': csrf() }
    });
  } finally {
    clearSession();
  }
}

export function qs(params) {
  const p = new URLSearchParams();
  for (const [k, v] of Object.entries(params || {})) {
    if (v !== undefined && v !== null && v !== '') p.set(k, v);
  }
  const s = p.toString();
  return s ? `?${s}` : '';
}
