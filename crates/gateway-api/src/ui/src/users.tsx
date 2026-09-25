import { useState, useEffect } from 'preact/hooks';
import { apiJson } from './api.js';
import { esc, formatDate } from './utils.js';

interface User {
  id: string;
  email: string;
  display_name: string;
  role: string;
  auth_method: string;
  created_at: string;
  updated_at: string;
}

export function Users() {
  const [users, setUsers] = useState<User[]>([]);
  useEffect(() => {
    apiJson<{ users?: User[] }>('/v1/users')
      .then((d) => setUsers(d.users || []))
      .catch(() => setUsers([]));
  }, []);

  return (
    <div class="keys-wrap">
      <div class="card">
        <h3>Users</h3>
        <div class="tbl-wrap">
          <table>
            <thead>
              <tr>
                <th>Name</th>
                <th>Email</th>
                <th>Role</th>
                <th>Created</th>
                <th>Updated</th>
              </tr>
            </thead>
            <tbody>
              {users.length === 0 && (
                <tr>
                  <td colspan={5} class="empty">
                    No users found
                  </td>
                </tr>
              )}
              {users.map((u) => (
                <tr key={u.id}>
                  <td>{esc(u.display_name)}</td>
                  <td>{esc(u.email)}</td>
                  <td>
                    <span style={`color:${u.role === 'admin' ? 'var(--hl)' : 'var(--text-dim)'}`}>
                      {esc(u.role)}
                    </span>
                  </td>
                  <td>{formatDate(u.created_at)}</td>
                  <td>{formatDate(u.updated_at)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
