import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, esc, formatDate } from '../api.js';
const html = htm.bind(h);

export function Users() {
  const [users, setUsers] = useState([]);
  useEffect(() => {
    apiJson('/v1/users').then(d => setUsers(d.users || d || [])).catch(() => setUsers([]));
  }, []);

  return html`
    <div class="keys-wrap">
      <div class="card"><h3>Users</h3>
        <div class="tbl-wrap"><table>
          <thead><tr><th>Username</th><th>Email</th><th>Role</th><th>Created</th><th>Last Login</th></tr></thead>
          <tbody>
            ${users.length===0 && html`<tr><td colspan="5" class="empty">No users found</td></tr>`}
            ${users.map(u=>html`<tr key=${u.id||u.username}>
              <td>${esc(u.username)}</td><td>${esc(u.email||'—')}</td>
              <td><span style="color:${u.role==='admin'?'var(--hl)':'var(--text-dim)'}">${esc(u.role)}</span></td>
              <td>${formatDate(u.created_at)}</td><td>${u.last_login_at?formatDate(u.last_login_at):'—'}</td>
            </tr>`)}
          </tbody>
        </table></div>
      </div>
    </div>`;
}
