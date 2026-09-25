import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, esc } from '../api.js';
const html = htm.bind(h);

function BarChart({ data, height = 120 }) {
  if (!data || data.length === 0) return html`<div class="empty">No data</div>`;
  const max = Math.max(...data.map(d => d.value), 1);
  const barWidth = Math.max(1, Math.floor(800 / data.length) - 2);
  return html`
    <svg viewBox="0 0 800 ${height}" style="width:100%;height:${height}px">
      ${data.map((d, i) => {
        const x = i * (barWidth + 2);
        const barH = (d.value / max) * (height - 20);
        return html`
          <rect key=${i} x=${x} y=${height - barH - 10} width=${barWidth} height=${barH}
            fill="var(--hl)" rx="2" opacity="0.8">
            <title>${d.label}: ${d.value}</title>
          </rect>
          ${barWidth > 20 && html`<text x=${x + barWidth/2} y=${height - 2} text-anchor="middle"
            fill="var(--text-dim)" font-size="9">${d.label}</text>`}
        `;
      })}
    </svg>
  `;
}

export function UsageDashboard() {
  const [stats, setStats] = useState(null);
  const [period, setPeriod] = useState('day');

  useEffect(() => {
    apiJson('/v1/usage/stats?period=' + period).then(setStats).catch(() => setStats(null));
  }, [period]);

  // Build chart data from hourly breakdown if available
  const chartData = stats?.hourly
    ? Object.entries(stats.hourly).map(([h, v]) => ({ label: h + ':00', value: v.requests || 0 }))
    : [];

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
      ${chartData.length > 0 && html`
        <div class="chart-wrap" style="margin-top:16px">
          <h3>Requests Over Time</h3>
          <${BarChart} data=${chartData} />
        </div>`}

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
