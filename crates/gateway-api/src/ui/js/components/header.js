import { h } from 'https://esm.sh/preact@10.25.4';
import htm from 'https://esm.sh/htm@3.1.1';
import { clearToken, getUserRole } from '../api.js';
import { navigate } from '../router.js';
const html = htm.bind(h);

export function Header({ route }) {
  function handleLogout() {
    clearToken();
    navigate('/login');
  }

  const isAdmin = getUserRole() === 'admin';

  return html`
    <header>
      <h1>Tributary Playground</h1>
      <nav>
        <a href="#/" class=${route === '/' || route === '/chat' ? 'active' : ''}>Chat</a>
        <a href="#/keys" class=${route === '/keys' ? 'active' : ''}>Keys</a>
        <a href="#/users" class=${route === '/users' ? 'active' : ''}>Users</a>
        ${isAdmin && html`
          <a href="#/usage" class=${route === '/usage' ? 'active' : ''}>Usage</a>
          <a href="#/operations" class=${route === '/operations' ? 'active' : ''}>Operations</a>
          <a href="#/providers" class=${route === '/providers' ? 'active' : ''}>Providers</a>
        `}
      </nav>
      <button class="btn-ghost btn-sm" onClick=${handleLogout}>Logout</button>
    </header>
  `;
}
