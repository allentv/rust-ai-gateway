import { isLoggedIn } from './auth.js';

const VIEWS: Record<string, string> = {
  '/': 'view-chat',
  '/chat': 'view-chat',
  '/login': 'view-login',
  '/keys': 'view-keys',
  '/users': 'view-users',
  '/usage': 'view-usage',
  '/operations': 'view-operations',
  '/providers': 'view-providers',
};

export function getRoute(): string {
  const hash = window.location.hash.slice(1) || '/';
  if (!isLoggedIn()) return '/login';
  if (hash === '/login') return '/';
  return VIEWS[hash] ? hash : '/';
}

export function navigate(route: string): void {
  if (!isLoggedIn() && route !== '/login') route = '/login';
  window.location.hash = '#' + route;
}

export function onRouteChange(cb: () => void): void {
  window.addEventListener('hashchange', cb);
}
