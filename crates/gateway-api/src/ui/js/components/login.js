import { h } from 'https://esm.sh/preact@10.25.4';
import { useState } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, toast, setToken } from '../api.js';
import { navigate } from '../router.js';
const html = htm.bind(h);

export function Login() {
  const [error, setError] = useState('');
  const [loading, setLoading] = useState(false);

  async function handleSubmit(e) {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      const data = await apiJson('/v1/auth/login', {
        method: 'POST',
        body: JSON.stringify({
          username: e.target.username.value.trim(),
          password: e.target.password.value
        })
      });
      if (data.token) {
        setToken(data.token);
        navigate('/');
        toast('Signed in', 'success');
      } else {
        throw { message: 'No token in response' };
      }
    } catch (err) {
      setError(err.message || 'Login failed');
    } finally {
      setLoading(false);
    }
  }

  return html`
    <div class="login-wrap">
      <div class="login-card">
        <div class="logo">▲</div>
        <h2>Tributary Playground</h2>
        <p class="subtitle">Sign in to manage your gateway</p>
        ${error && html`<div class="error-msg">${error}</div>`}
        <form onSubmit=${handleSubmit}>
          <div class="form-group">
            <label>Username or Email</label>
            <input name="username" type="text" required autoComplete="username" placeholder="admin" />
          </div>
          <div class="form-group">
            <label>Password</label>
            <input name="password" type="password" required autoComplete="current-password" placeholder="••••••••" />
          </div>
          <button type="submit" class="btn" style="width:100%;margin-top:8px" disabled=${loading}>
            ${loading ? 'Signing in…' : 'Sign In'}
          </button>
        </form>
      </div>
    </div>
  `;
}
