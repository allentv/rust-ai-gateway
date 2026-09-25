import { render } from 'preact';
import { useState, useEffect } from 'preact/hooks';
import { clearToken, getUserRole } from './auth.js';
import { getRoute, onRouteChange, navigate } from './router.js';
import { Chat } from './chat.js';
import { Keys } from './keys.js';
import { Users } from './users.js';
import styles from './login.module.css';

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

  return (
    <div class={styles.wrap}>
      <div class={styles.card}>
        <div class={styles.logo}>▲</div>
        <h2>Tributary Playground</h2>
        <p class={styles.subtitle}>Sign in to manage your gateway</p>
        {error && <div class={styles.error}>{error}</div>}
        <form onSubmit={handleSubmit}>
          <div class="form-group">
            <label>Email</label>
            <input
              name="email"
              type="email"
              required
              autoComplete="email"
              placeholder="admin@example.com"
            />
          </div>
          <div class="form-group">
            <label>Password</label>
            <input
              name="password"
              type="password"
              required
              autoComplete="current-password"
              placeholder="••••••••"
            />
          </div>
          <button type="submit" class="btn" style="width:100%;margin-top:8px" disabled={loading}>
            {loading ? 'Signing in…' : 'Sign In'}
          </button>
        </form>
      </div>
    </div>
  );
}

function Header({ route }: { route: string }) {
  const isAdmin = getUserRole() === 'admin';
  return (
    <header>
      <h1>Tributary Playground</h1>
      <nav>
        <a href="#/" class={route === '/' ? 'active' : ''}>
          Chat
        </a>
        <a href="#/keys" class={route === '/keys' ? 'active' : ''}>
          Keys
        </a>
        <a href="#/users" class={route === '/users' ? 'active' : ''}>
          Users
        </a>
        {isAdmin && (
          <a href="#/usage" class={route === '/usage' ? 'active' : ''}>
            Usage
          </a>
        )}
        {isAdmin && (
          <a href="#/operations" class={route === '/operations' ? 'active' : ''}>
            Operations
          </a>
        )}
        {isAdmin && (
          <a href="#/providers" class={route === '/providers' ? 'active' : ''}>
            Providers
          </a>
        )}
      </nav>
      <button
        class="btn-ghost btn-sm"
        onClick={() => {
          clearToken();
          navigate('/login');
        }}
      >
        Logout
      </button>
    </header>
  );
}

function UsageDashboard() {
  return (
    <div class="dash-wrap">
      <h2>Usage Dashboard</h2>
      <p>Coming soon</p>
    </div>
  );
}

function OperationsDashboard() {
  return (
    <div class="dash-wrap">
      <h2>Operations</h2>
      <p>Coming soon</p>
    </div>
  );
}

function Providers() {
  return (
    <div class="dash-wrap">
      <h2>Providers</h2>
      <p>Coming soon</p>
    </div>
  );
}

function App() {
  const [route, setRoute] = useState(getRoute());
  useEffect(() => {
    onRouteChange(() => setRoute(getRoute()));
  }, []);

  if (route === '/login') return <Login />;

  const view =
    route === '/keys' ? (
      <Keys />
    ) : route === '/users' ? (
      <Users />
    ) : route === '/usage' ? (
      <UsageDashboard />
    ) : route === '/operations' ? (
      <OperationsDashboard />
    ) : route === '/providers' ? (
      <Providers />
    ) : (
      <Chat />
    );

  return (
    <>
      <Header route={route} />
      <main>{view}</main>
      <div id="toast" />
    </>
  );
}

render(<App />, document.getElementById('app')!);
