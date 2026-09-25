import { getToken } from './auth.js';

export async function apiFetch(path: string, opts: RequestInit = {}): Promise<Response> {
  const token = getToken();
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...(opts.headers as Record<string, string>),
  };
  if (token) headers['Authorization'] = 'Bearer ' + token;
  return fetch(path, { ...opts, headers });
}

export async function apiJson<T = Record<string, unknown>>(
  path: string,
  opts: RequestInit = {},
): Promise<T> {
  const resp = await apiFetch(path, opts);
  if (!resp.ok) {
    const body = await resp.json().catch(() => ({}));
    throw { status: resp.status, message: body.error || body.message || 'Request failed', body };
  }
  return resp.json();
}
