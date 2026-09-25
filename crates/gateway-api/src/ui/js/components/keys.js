import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, toast, esc, formatDate } from '../api.js';
const html = htm.bind(h);

export function Keys() {
  const [keys, setKeys] = useState([]);
  const [keyName, setKeyName] = useState('');
  const [rateLimit, setRateLimit] = useState('');
  const [metadata, setMetadata] = useState('');
  const [revealKey, setRevealKey] = useState('');
  const [loading, setLoading] = useState(false);
  const [expandedKey, setExpandedKey] = useState(null);
  const [keyRequests, setKeyRequests] = useState([]);
  const [editingKey, setEditingKey] = useState(null);
  const [editRateLimit, setEditRateLimit] = useState('');
  const [editMetadata, setEditMetadata] = useState('');

  async function loadKeys() {
    try { const d = await apiJson('/v1/keys'); setKeys(d.keys || d || []); }
    catch { setKeys([]); }
  }
  useEffect(() => { loadKeys(); }, []);

  async function createKey() {
    if (!keyName.trim()) { toast('Enter a key name', 'error'); return; }
    setLoading(true);
    try {
      const body = { name: keyName };
      if (rateLimit) body.rate_limit = parseInt(rateLimit, 10);
      if (metadata.trim()) {
        try { body.metadata = JSON.parse(metadata); }
        catch { toast('Invalid JSON in metadata', 'error'); setLoading(false); return; }
      }
      const d = await apiJson('/v1/keys', { method: 'POST', body: JSON.stringify(body) });
      if (d.key || d.api_key || d.full_key) setRevealKey(d.key || d.api_key || d.full_key);
      setKeyName(''); setRateLimit(''); setMetadata('');
      loadKeys(); toast('Key created', 'success');
    } catch (err) { toast(err.message || 'Failed', 'error'); }
    finally { setLoading(false); }
  }

  async function updateKey(id) {
    try {
      const body = {};
      if (editRateLimit) body.rate_limit = parseInt(editRateLimit, 10);
      if (editMetadata.trim()) {
        try { body.metadata = JSON.parse(editMetadata); }
        catch { toast('Invalid JSON in metadata', 'error'); return; }
      }
      await apiJson('/v1/keys/' + id, { method: 'PATCH', body: JSON.stringify(body) });
      setEditingKey(null); loadKeys(); toast('Key updated', 'success');
    } catch (err) { toast(err.message || 'Failed', 'error'); }
  }

  async function revokeKey(id, name) {
    if (!confirm(`Revoke "${name}"?`)) return;
    try { await apiJson('/v1/keys/' + id, { method: 'DELETE' }); toast('Revoked', 'success'); loadKeys(); }
    catch (err) { toast(err.message || 'Failed', 'error'); }
  }

  async function toggleExpand(id) {
    if (expandedKey === id) { setExpandedKey(null); return; }
    setExpandedKey(id);
    try { const d = await apiJson('/v1/keys/' + id + '/requests'); setKeyRequests(d.requests || []); }
    catch { setKeyRequests([]); }
  }

  return html`
    <div class="keys-wrap">
      <div class="card">
        <h3>Create API Key</h3>
        <div class="card-row">
          <div class="form-group"><label>Name</label>
            <input value=${keyName} onInput=${e => setKeyName(e.target.value)} placeholder="my-key" /></div>
          <div class="form-group"><label>Rate Limit (req/min)</label>
            <input type="number" value=${rateLimit} onInput=${e => setRateLimit(e.target.value)} placeholder="optional" min="1" /></div>
        </div>
        <div class="form-group"><label>Metadata (JSON)</label>
          <textarea value=${metadata} onInput=${e => setMetadata(e.target.value)} placeholder='{"env":"production"}' rows="2" style="resize:vertical;min-height:36px;font-size:13px;font-family:var(--mono)" /></div>
        <button class="btn" onClick=${createKey} disabled=${loading} style="margin-top:8px">${loading ? 'Creating…' : 'Create Key'}</button>
        ${revealKey && html`
          <div class="key-reveal">
            <div class="label">Copy now — not shown again.</div>
            <code>${revealKey}</code>
            <button class="btn btn-sm btn-outline" onClick=${() => navigator.clipboard.writeText(revealKey).then(() => toast('Copied','success'))}>Copy</button>
          </div>`}
      </div>
      <div class="card">
        <h3>API Keys</h3>
        <div class="tbl-wrap">
          <table>
            <thead><tr><th>Name</th><th>Prefix</th><th>Rate Limit</th><th>Created</th><th>Last Used</th><th>Requests</th><th>Tokens</th><th>Actions</th></tr></thead>
            <tbody>
              ${keys.length === 0 && html`<tr><td colspan="8" class="empty">No API keys yet</td></tr>`}
              ${keys.map(k => html`
                <tr key=${k.id}>
                  <td>${esc(k.name)}</td><td><code>${esc(k.prefix||'—')}</code></td>
                  <td>${k.rate_limit ?? '—'}</td>
                  <td>${formatDate(k.created_at)}</td><td>${k.last_used_at ? formatDate(k.last_used_at) : '—'}</td>
                  <td>${k.request_count??0}</td><td>${k.token_count??0}</td>
                  <td class="actions">
                    <button class="btn btn-sm btn-ghost" onClick=${() => {
                      setEditingKey(k.id); setEditRateLimit(k.rate_limit||''); setEditMetadata(k.metadata?JSON.stringify(k.metadata):'');
                    }}>Edit</button>
                    <button class="btn btn-sm btn-ghost" onClick=${() => toggleExpand(k.id)}>${expandedKey===k.id?'▾':'▸'} History</button>
                    <button class="btn btn-sm btn-danger" onClick=${() => revokeKey(k.id,k.name)}>Revoke</button>
                  </td>
                </tr>
                ${editingKey===k.id && html`<tr key=${k.id+'-edit'}><td colspan="8"><div class="key-expand">
                  <div class="card-row">
                    <div class="form-group"><label>Rate Limit (req/min)</label>
                      <input type="number" value=${editRateLimit} onInput=${e=>setEditRateLimit(e.target.value)} min="1"/></div>
                    <div class="form-group"><label>Metadata (JSON)</label>
                      <textarea value=${editMetadata} onInput=${e=>setEditMetadata(e.target.value)} rows="2" style="resize:vertical;min-height:36px;font-size:13px;font-family:var(--mono)"/></div>
                  </div>
                  <div style="display:flex;gap:8px;margin-top:8px">
                    <button class="btn btn-sm" onClick=${()=>updateKey(k.id)}>Save</button>
                    <button class="btn btn-sm btn-outline" onClick=${()=>setEditingKey(null)}>Cancel</button>
                  </div>
                </div></td></tr>`}
                ${expandedKey===k.id && html`<tr key=${k.id+'-exp'}><td colspan="8"><div class="key-expand">
                  ${keyRequests.length===0 ? html`<div class="empty">No requests yet</div>`
                    : html`<table><thead><tr><th>Time</th><th>Model</th><th>Tokens</th><th>Latency</th><th>Status</th></tr></thead>
                      <tbody>${keyRequests.map(r=>html`<tr><td>${formatDate(r.timestamp)}</td><td>${esc(r.model)}</td><td>${r.tokens}</td><td>${r.latency_ms}ms</td><td>${r.status}</td></tr>`)}</tbody></table>`}
                </div></td></tr>`}
              `)}
            </tbody>
          </table>
        </div>
      </div>
    </div>`;
}
