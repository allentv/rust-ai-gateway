import { h } from 'preact';
import { useState, useEffect } from 'preact/hooks';
import { apiJson } from './api.js';
import { toast } from './toast.js';
import { esc, formatDate } from './utils.js';

interface Key {
  id: string; label: string; key_prefix: string;
  created_at: string; revoked_at?: string; metadata?: Record<string, unknown>;
}

export function Keys() {
  const [keys, setKeys] = useState<Key[]>([]);
  const [keyName, setKeyName] = useState('');
  const [metadata, setMetadata] = useState('');
  const [revealKey, setRevealKey] = useState('');
  const [loading, setLoading] = useState(false);

  async function loadKeys() {
    try { const d = await apiJson<{ keys?: Key[] }>('/v1/keys'); setKeys(d.keys || []); }
    catch { setKeys([]); }
  }
  useEffect(() => { loadKeys(); }, []);

  async function createKey() {
    if (!keyName.trim()) { toast('Enter a key name', 'error'); return; }
    setLoading(true);
    try {
      const body: Record<string, unknown> = { label: keyName };
      if (metadata.trim()) { try { body.metadata = JSON.parse(metadata); } catch { toast('Invalid JSON', 'error'); setLoading(false); return; } }
      const d = await apiJson<{ key?: string; api_key?: string; full_key?: string }>('/v1/keys', { method: 'POST', body: JSON.stringify(body) });
      const fk = d.key || d.api_key || d.full_key;
      if (fk) setRevealKey(fk);
      setKeyName(''); setMetadata('');
      loadKeys(); toast('Key created', 'success');
    } catch (err: unknown) { toast(err instanceof Error ? err.message : 'Failed', 'error'); }
    finally { setLoading(false); }
  }

  async function revokeKey(id: string, label: string) {
    if (!confirm(`Revoke "${label}"?`)) return;
    try { await apiJson(`/v1/keys/${id}`, { method: 'DELETE' }); toast('Revoked', 'success'); loadKeys(); }
    catch (err: unknown) { toast(err instanceof Error ? err.message : 'Failed', 'error'); }
  }

  return h('div', { class: 'keys-wrap' },
    h('div', { class: 'card' },
      h('h3', null, 'Create API Key'),
      h('div', { class: 'card-row' },
        h('div', { class: 'form-group' }, h('label', null, 'Label'), h('input', { value: keyName, onInput: (e: Event) => setKeyName((e.target as HTMLInputElement).value), placeholder: 'my-key' })),
      ),
      h('div', { class: 'form-group' }, h('label', null, 'Metadata (JSON)'), h('textarea', { value: metadata, onInput: (e: Event) => setMetadata((e.target as HTMLTextAreaElement).value), placeholder: '{"env":"production"}', rows: 2, style: 'resize:vertical;min-height:36px;font-size:13px;font-family:var(--mono)' })),
      h('button', { class: 'btn', onClick: createKey, disabled: loading, style: 'margin-top:8px' }, loading ? 'Creating…' : 'Create Key'),
      revealKey && h('div', { class: 'key-reveal' },
        h('div', { class: 'label' }, 'Copy now — not shown again.'),
        h('code', null, revealKey),
        h('button', { class: 'btn btn-sm btn-outline', onClick: () => navigator.clipboard.writeText(revealKey).then(() => toast('Copied', 'success')) }, 'Copy'),
      ),
    ),
    h('div', { class: 'card' },
      h('h3', null, 'API Keys'),
      h('div', { class: 'tbl-wrap' },
        h('table', null,
          h('thead', null,
            h('tr', null,
              h('th', null, 'Label'), h('th', null, 'Prefix'), h('th', null, 'Created'), h('th', null, 'Actions'),
            ),
          ),
          h('tbody', null,
            keys.length === 0 && h('tr', null, h('td', { colspan: 4, class: 'empty' }, 'No API keys yet')),
            ...keys.map(k => h('tr', { key: k.id },
              h('td', null, esc(k.label)),
              h('td', null, h('code', null, esc(k.key_prefix))),
              h('td', null, formatDate(k.created_at)),
              h('td', { class: 'actions' },
                h('button', { class: 'btn btn-sm btn-danger', onClick: () => revokeKey(k.id, k.label) }, 'Revoke'),
              ),
            )),
          ),
        ),
      ),
    ),
  );
}
