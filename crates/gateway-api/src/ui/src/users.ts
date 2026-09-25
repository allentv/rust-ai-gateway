import { h } from 'preact';
import { useState, useEffect } from 'preact/hooks';
import { apiJson } from './api.js';
import { esc, formatDate } from './utils.js';

interface User {
  id: string; email: string; display_name: string; role: string;
  auth_method: string; created_at: string; updated_at: string;
}

export function Users() {
  const [users, setUsers] = useState<User[]>([]);
  useEffect(() => {
    apiJson<{ users?: User[] }>('/v1/users').then(d => setUsers(d.users || [])).catch(() => setUsers([]));
  }, []);

  return h('div', { class: 'keys-wrap' },
    h('div', { class: 'card' },
      h('h3', null, 'Users'),
      h('div', { class: 'tbl-wrap' },
        h('table', null,
          h('thead', null, h('tr', null, h('th', null, 'Name'), h('th', null, 'Email'), h('th', null, 'Role'), h('th', null, 'Created'), h('th', null, 'Updated'))),
          h('tbody', null,
            users.length === 0 && h('tr', null, h('td', { colspan: 5, class: 'empty' }, 'No users found')),
            ...users.map(u => h('tr', { key: u.id },
              h('td', null, esc(u.display_name)),
              h('td', null, esc(u.email)),
              h('td', null, h('span', { style: `color:${u.role === 'admin' ? 'var(--hl)' : 'var(--text-dim)'}` }, esc(u.role))),
              h('td', null, formatDate(u.created_at)),
              h('td', null, formatDate(u.updated_at)),
            )),
          ),
        ),
      ),
    ),
  );
}
