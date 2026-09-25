import { isLoggedIn } from './api.js';

const VIEWS = {
  '/': 'view-chat',
  '/chat': 'view-chat',
  '/login': 'view-login',
  '/keys': 'view-keys',
  '/users': 'view-users',
  '/usage': 'view-usage',
  '/operations': 'view-operations',
  '/providers': 'view-providers',
};

export function getRoute() {
  const hash = window.location.hash.slice(1) || '/';
  if (!isLoggedIn()) return '/login';
  if (hash === '/login') return '/';
  return VIEWS[hash] ? hash : '/';
}

export function navigate(route) {
  if (!isLoggedIn() && route !== '/login') route = '/login';
  window.location.hash = '#' + route;
}

export function onRouteChange(cb) {
  window.addEventListener('hashchange', cb);
}
