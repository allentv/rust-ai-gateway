import { h, render } from 'preact';
import { useState, useEffect } from 'preact/hooks';
import { isLoggedIn, clearToken, getUserRole } from './auth.js';
import { getRoute, onRouteChange, navigate } from './router.js';
import { Chat } from './chat.js';
import { Keys } from './keys.js';
import { Users } from './users.js';

function Login() {
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);

  async function handleSubmit(e: Event) {
    e.preventDefault();
    const form = e.target as HTMLFormElement;
    setError('');
    setLoading(true);
    try {
      const resp = await fetch('/v1/auth/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          email: (form.elements.namedItem('email') as HTMLInputElement).value.trim(),
          password: (form.elements.namedItem('password') as HTMLInputElement).value,
        }),
      });
      const data = await resp.json();
      if (data.token) {
        localStorage.setItem('token', data.token);
        navigate('/');
      } else {
        setError('No token in response');
      }
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : 'Login failed');
    } finally {
      setLoading(false);
    }
  }

  return h('div', { class: 'login-wrap' },
    h('div', { class: 'login-card' },
      h('div', { class: 'logo' }, '▲'),
      h('h2', null, 'Tributary Playground'),
      h('p', { class: 'subtitle' }, 'Sign in to manage your gateway'),
      error && h('div', { class: 'error-msg' }, error),
      h('form', { onSubmit: handleSubmit },
        h('div', { class: 'form-group' }, h('label', null, 'Email'), h('input', { name: 'email', type: 'email', required: true, autoComplete: 'email', placeholder: 'admin@example.com' })),
        h('div', { class: 'form-group' }, h('label', null, 'Password'), h('input', { name: 'password', type: 'password', required: true, autoComplete: 'current-password', placeholder: '••••••••' })),
        h('button', { type: 'submit', class: 'btn', style: 'width:100%;margin-top:8px', disabled: loading }, loading ? 'Signing in…' : 'Sign In'),
      ),
    ),
  );
}

function Header({ route }: { route: string }) {
  const isAdmin = getUserRole() === 'admin';
  return h('header', null,
    h('h1', null, 'Tributary Playground'),
    h('nav', null,
      h('a', { href: '#/', class: route === '/' ? 'active' : '' }, 'Chat'),
      h('a', { href: '#/keys', class: route === '/keys' ? 'active' : '' }, 'Keys'),
      h('a', { href: '#/users', class: route === '/users' ? 'active' : '' }, 'Users'),
      isAdmin && h('a', { href: '#/usage', class: route === '/usage' ? 'active' : '' }, 'Usage'),
      isAdmin && h('a', { href: '#/operations', class: route === '/operations' ? 'active' : '' }, 'Operations'),
      isAdmin && h('a', { href: '#/providers', class: route === '/providers' ? 'active' : '' }, 'Providers'),
    ),
    h('button', { class: 'btn-ghost btn-sm', onClick: () => { clearToken(); navigate('/login'); } }, 'Logout'),
  );
}

function UsageDashboard() {
  return h('div', { class: 'dash-wrap' }, h('h2', null, 'Usage Dashboard'), h('p', null, 'Coming soon'));
}

function OperationsDashboard() {
  return h('div', { class: 'dash-wrap' }, h('h2', null, 'Operations'), h('p', null, 'Coming soon'));
}

function Providers() {
  return h('div', { class: 'dash-wrap' }, h('h2', null, 'Providers'), h('p', null, 'Coming soon'));
}

function App() {
  const [route, setRoute] = useState(getRoute());
  useEffect(() => { onRouteChange(() => setRoute(getRoute())); }, []);

  if (route === '/login') return h(Login, null);

  const view = route === '/keys' ? h(Keys, null)
    : route === '/users' ? h(Users, null)
    : route === '/usage' ? h(UsageDashboard, null)
    : route === '/operations' ? h(OperationsDashboard, null)
    : route === '/providers' ? h(Providers, null)
    : h(Chat, null);

  return h('div', { id: 'app-inner' },
    h(Header, { route }),
    h('main', null, view),
    h('div', { id: 'toast' }),
  );
}

render(h(App, null), document.getElementById('app')!);
