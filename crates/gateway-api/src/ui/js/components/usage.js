import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, esc } from '../api.js';
const html = htm.bind(h);

export function UsageDashboard() {
  const [stats, setStats] = useState(null);
  const [period, setPeriod] = useState('day');

  useEffect(() => {
    apiJson('/v1/usage/stats?period=' + period).then(setStats).catch(() => setStats(null));
  }, [period]);

  return html`
    <div class="dash-wrap">
      <h2>Usage Dashboard</h2>
      <div style="display:flex;gap:8px;margin-bottom:16px">
        ${['day','week','month'].map(p=>html`
          <button key=${p} class="btn btn-sm ${period===p?'':'btn-outline'}" onClick=${()=>setPeriod(p)}>
            ${p==='day'?'Today':p==='week'?'This Week':'This Month'}
          </button>`)}
      </div>
      <div class="stat-cards">
        <div class="stat-card"><div class="value">${stats?.total_requests??'—'}</div><div class="label">Requests</div></div>
        <div class="stat-card"><div class="value">${stats?.total_tokens??'—'}</div><div class="label">Tokens</div></div>
        <div class="stat-card"><div class="value">${stats?.total_cost!=null?'$'+(stats.total_cost/1e6).toFixed(2):'—'}</div><div class="label">Cost</div></div>
      </div>
      ${stats?.by_model && html`
        <div class="card" style="margin-top:16px"><h3>Usage by Model</h3>
          <div class="tbl-wrap"><table>
            <thead><tr><th>Model</th><th>Requests</th><th>Tokens</th><th>Cost</th></tr></thead>
            <tbody>${Object.entries(stats.by_model).map(([m,d])=>html`
              <tr key=${m}><td>${esc(m)}</td><td>${d.requests??0}</td><td>${d.tokens??0}</td>
              <td>${d.cost!=null?'$'+(d.cost/1e6).toFixed(4):'—'}</td></tr>`)}
            </tbody>
          </table></div>
        </div>`}
    </div>`;
}
