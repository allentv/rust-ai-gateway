import { h, render } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { isLoggedIn } from './api.js';
import { getRoute, onRouteChange } from './router.js';
import { Toast } from './components/toast.js';
import { Login } from './components/login.js';
import { Header } from './components/header.js';
import { Chat } from './components/chat.js';
import { Keys } from './components/keys.js';
import { Users } from './components/users.js';
import { UsageDashboard } from './components/usage.js';
import { OperationsDashboard } from './components/operations.js';
import { Providers } from './components/providers.js';

const html = htm.bind(h);

function App() {
  const [route, setRoute] = useState(getRoute());

  useEffect(() => {
    onRouteChange(() => setRoute(getRoute()));
  }, []);

  if (route === '/login') return html`<${Login} />`;

  return html`
    <${Header} route=${route} />
    <main>
      ${route === '/' || route === '/chat' ? html`<${Chat} />` :
        route === '/keys' ? html`<${Keys} />` :
        route === '/users' ? html`<${Users} />` :
        route === '/usage' ? html`<${UsageDashboard} />` :
        route === '/operations' ? html`<${OperationsDashboard} />` :
        route === '/providers' ? html`<${Providers} />` :
        html`<${Chat} />`}
    </main>
    <${Toast} />
  `;
}

render(html`<${App} />`, document.getElementById('app'));
