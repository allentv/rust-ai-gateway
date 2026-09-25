import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, toast, formatDate, esc } from '../api.js';
const html = htm.bind(h);

export function OperationsDashboard() {
  const [cache, setCache] = useState(null);
  const [errors, setErrors] = useState(null);
  const [providers, setProviders] = useState([]);
  const [updated, setUpdated] = useState(null);
  const [checkingHealth, setCheckingHealth] = useState(null);

  async function refresh() {
    try {
      const [c, e, p] = await Promise.all([
        apiJson('/v1/cache/stats').catch(()=>null),
        apiJson('/v1/errors/stats').catch(()=>null),
        apiJson('/v1/providers/health').catch(()=>({providers:[]})),
      ]);
      setCache(c); setErrors(e); setProviders(p.providers||[]); setUpdated(new Date().toLocaleTimeString());
    } catch { /* partial ok */ }
  }

  useEffect(() => { refresh(); const i = setInterval(refresh, 30000); return ()=>clearInterval(i); }, []);

  async function clearCache() {
    if (!confirm('Clear cache?')) return;
    try { await apiJson('/v1/cache',{method:'DELETE'}); toast('Cleared','success'); refresh(); }
    catch (err) { toast(err.message||'Failed','error'); }
  }

  async function checkProviderHealth(name) {
    setCheckingHealth(name);
    try { await apiJson('/v1/providers/'+name+'/health',{method:'POST'}); toast('Checked','success'); refresh(); }
    catch (err) { toast(err.message||'Failed','error'); }
    finally { setCheckingHealth(null); }
  }

  return html`
    <div class="dash-wrap">
      <div style="display:flex;justify-content:space-between;align-items:center">
        <h2>Operations</h2>
        <div style="display:flex;gap:8px;align-items:center">
          ${updated && html`<span style="font-size:12px;color:var(--text-dim)">Updated: ${updated}</span>`}
          <button class="btn btn-sm btn-outline" onClick=${refresh}>Refresh</button>
        </div>
      </div>
      <div class="stat-cards">
        <div class="stat-card"><div class="value">${cache?.hit_rate!=null?(cache.hit_rate*100).toFixed(1)+'%':'—'}</div><div class="label">Cache Hit Rate</div></div>
        <div class="stat-card"><div class="value">${cache?.hits??'—'}</div><div class="label">Cache Hits</div></div>
        <div class="stat-card"><div class="value">${cache?.misses??'—'}</div><div class="label">Cache Misses</div></div>
        <div class="stat-card"><div class="value">${errors?.error_rate??'—'}</div><div class="label">Errors/min</div></div>
      </div>
      <div class="card">
        <div style="display:flex;justify-content:space-between;align-items:center">
          <h3>Cache</h3>
          <button class="btn btn-sm btn-danger" onClick=${clearCache}>Clear Cache</button>
        </div>
      </div>
      ${errors?.recent && html`
        <div class="card"><h3>Recent Errors</h3>
          <div class="tbl-wrap"><table>
            <thead><tr><th>Time</th><th>Endpoint</th><th>Status</th><th>Message</th></tr></thead>
            <tbody>${errors.recent.map((e,i)=>html`<tr key=${i}>
              <td>${formatDate(e.timestamp)}</td><td>${esc(e.endpoint)}</td>
              <td><span style="color:${e.status>=500?'var(--danger)':'var(--hl)'}">${e.status}</span></td>
              <td style="max-width:300px;overflow:hidden;text-overflow:ellipsis">${esc(e.message)}</td>
            </tr>`)}</tbody>
          </table></div>
        </div>`}

      ${providers.length>0 && html`
        <div class="card"><h3>Provider Health</h3>
          <div class="tbl-wrap"><table>
            <thead><tr><th>Provider</th><th>Status</th><th>Last Check</th><th>Latency</th><th>Actions</th></tr></thead>
            <tbody>${providers.map(p=>html`<tr key=${p.name}>
              <td>${esc(p.name)}</td>
              <td><span style="color:${p.status==='healthy'?'var(--success)':'var(--danger)'}">${p.status}</span></td>
              <td>${p.last_check?formatDate(p.last_check):'—'}</td><td>${p.latency_ms!=null?p.latency_ms+'ms':'—'}</td>
              <td><button class="btn btn-sm btn-outline" onClick=${()=>checkProviderHealth(p.name)} disabled=${checkingHealth===p.name}>
                ${checkingHealth===p.name?'Checking…':'Check Health'}</button></td>
            </tr>`)}</tbody>
          </table></div>
        </div>`}
    </div>`;
}
