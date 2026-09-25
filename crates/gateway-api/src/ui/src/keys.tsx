import { useState, useEffect } from 'preact/hooks';
import { apiJson } from './api.js';
import { toast } from './toast.js';
import { esc, formatDate } from './utils.js';
import styles from './keys.module.css';

interface Key {
  id: string;
  label: string;
  key_prefix: string;
  created_at: string;
  revoked_at?: string;
  metadata?: Record<string, unknown>;
}

export function Keys() {
  const [keys, setKeys] = useState<Key[]>([]);
  const [keyName, setKeyName] = useState('');
  const [metadata, setMetadata] = useState('');
  const [revealKey, setRevealKey] = useState('');
  const [loading, setLoading] = useState(false);

  async function loadKeys() {
    try {
      const d = await apiJson<{ keys?: Key[] }>('/v1/keys');
      setKeys(d.keys || []);
    } catch {
      setKeys([]);
    }
  }
  useEffect(() => {
    loadKeys();
  }, []);

  async function createKey() {
    if (!keyName.trim()) {
      toast('Enter a key name', 'error');
      return;
    }
    setLoading(true);
    try {
      const body: Record<string, unknown> = { label: keyName };
      if (metadata.trim()) {
        try {
          body.metadata = JSON.parse(metadata);
        } catch {
          toast('Invalid JSON', 'error');
          setLoading(false);
          return;
        }
      }
      const d = await apiJson<{ key?: string; api_key?: string; full_key?: string }>('/v1/keys', {
        method: 'POST',
        body: JSON.stringify(body),
      });
      const fk = d.key || d.api_key || d.full_key;
      if (fk) setRevealKey(fk);
      setKeyName('');
      setMetadata('');
      loadKeys();
      toast('Key created', 'success');
    } catch (err: unknown) {
      toast(err instanceof Error ? err.message : 'Failed', 'error');
    } finally {
      setLoading(false);
    }
  }

  async function revokeKey(id: string, label: string) {
    if (!confirm(`Revoke "${label}"?`)) return;
    try {
      await apiJson(`/v1/keys/${id}`, { method: 'DELETE' });
      toast('Revoked', 'success');
      loadKeys();
    } catch (err: unknown) {
      toast(err instanceof Error ? err.message : 'Failed', 'error');
    }
  }

  return (
    <div class={styles.wrap}>
      <div class="card">
        <h3>Create API Key</h3>
        <div class="card-row">
          <div class="form-group">
            <label>Label</label>
            <input
              value={keyName}
              onInput={(e) => setKeyName((e.target as HTMLInputElement).value)}
              placeholder="my-key"
            />
          </div>
        </div>
        <div class="form-group">
          <label>Metadata (JSON)</label>
          <textarea
            value={metadata}
            onInput={(e) => setMetadata((e.target as HTMLTextAreaElement).value)}
            placeholder='{"env":"production"}'
            rows={2}
            style="resize:vertical;min-height:36px;font-size:13px;font-family:var(--mono)"
          />
        </div>
        <button class="btn" onClick={createKey} disabled={loading} style="margin-top:8px">
          {loading ? 'Creating…' : 'Create Key'}
        </button>
        {revealKey && (
          <div class={styles.reveal}>
            <div class="label">Copy now — not shown again.</div>
            <code>{revealKey}</code>
            <button
              class="btn btn-sm btn-outline"
              onClick={() =>
                navigator.clipboard.writeText(revealKey).then(() => toast('Copied', 'success'))
              }
            >
              Copy
            </button>
          </div>
        )}
      </div>
      <div class="card">
        <h3>API Keys</h3>
        <div class="tbl-wrap">
          <table>
            <thead>
              <tr>
                <th>Label</th>
                <th>Prefix</th>
                <th>Created</th>
                <th>Actions</th>
              </tr>
            </thead>
            <tbody>
              {keys.length === 0 && (
                <tr>
                  <td colspan={4} class="empty">
                    No API keys yet
                  </td>
                </tr>
              )}
              {keys.map((k) => (
                <tr key={k.id}>
                  <td>{esc(k.label)}</td>
                  <td>
                    <code>{esc(k.key_prefix)}</code>
                  </td>
                  <td>{formatDate(k.created_at)}</td>
                  <td class="actions">
                    <button class="btn btn-sm btn-danger" onClick={() => revokeKey(k.id, k.label)}>
                      Revoke
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
