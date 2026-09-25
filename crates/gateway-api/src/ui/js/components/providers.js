import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiJson, toast, esc } from '../api.js';
const html = htm.bind(h);

export function Providers() {
  const [providers, setProviders] = useState([]);
  const [showForm, setShowForm] = useState(false);
  const [editing, setEditing] = useState(null);
  const [form, setForm] = useState({ name:'', base_url:'', api_key:'', models:'' });
  const [expandedProvider, setExpandedProvider] = useState(null);

  async function load() {
    try { const d = await apiJson('/v1/providers'); setProviders(d.providers||d||[]); }
    catch { setProviders([]); }
  }
  useEffect(() => { load(); }, []);

  function openAdd() { setEditing(null); setForm({name:'',base_url:'',api_key:'',models:''}); setShowForm(true); }
  function openEdit(p) { setEditing(p.name); setForm({name:p.name,base_url:p.base_url||'',api_key:'',models:(p.models||[]).join(', ')}); setShowForm(true); }

  async function submit(e) {
    e.preventDefault();
    const body = { base_url:form.base_url, api_key:form.api_key||undefined, models:form.models?form.models.split(',').map(s=>s.trim()).filter(Boolean):[] };
    try {
      if (editing) { await apiJson('/v1/providers/'+editing,{method:'PUT',body:JSON.stringify(body)}); toast('Updated','success'); }
      else { body.name=form.name; await apiJson('/v1/providers',{method:'POST',body:JSON.stringify(body)}); toast('Added','success'); }
      setShowForm(false); load();
    } catch (err) { toast(err.message||'Failed','error'); }
  }

  async function remove(name) {
    if (!confirm(`Remove "${name}"?`)) return;
    try { await apiJson('/v1/providers/'+name,{method:'DELETE'}); toast('Removed','success'); load(); }
    catch (err) { toast(err.message||'Failed','error'); }
  }

  async function health(name) {
    try { await apiJson('/v1/providers/'+name+'/health',{method:'POST'}); toast('Checked','success'); load(); }
    catch (err) { toast(err.message||'Failed','error'); }
  }

  async function toggle(name, enabled) {
    try { await apiJson('/v1/providers/'+name,{method:'PUT',body:JSON.stringify({enabled:!enabled})}); load(); }
    catch (err) { toast(err.message||'Failed','error'); }
  }

  return html`
    <div class="dash-wrap">
      <div style="display:flex;justify-content:space-between;align-items:center">
        <h2>Providers</h2>
        <button class="btn" onClick=${openAdd}>Add Provider</button>
      </div>
      ${showForm && html`
        <div class="card"><h3>${editing?'Edit':'Add'} Provider</h3>
          <form onSubmit=${submit}>
            <div class="card-row">
              <div class="form-group"><label>Name</label><input value=${form.name} onInput=${e=>setForm(f=>({...f,name:e.target.value}))} disabled=${!!editing} required placeholder="openai"/></div>
              <div class="form-group"><label>Base URL</label><input value=${form.base_url} onInput=${e=>setForm(f=>({...f,base_url:e.target.value}))} required placeholder="https://api.openai.com/v1"/></div>
            </div>
            <div class="card-row">
              <div class="form-group"><label>API Key</label><input type="password" value=${form.api_key} onInput=${e=>setForm(f=>({...f,api_key:e.target.value}))} placeholder=${editing?'Leave blank to keep':'sk-...'}/></div>
              <div class="form-group"><label>Models (comma-sep)</label><input value=${form.models} onInput=${e=>setForm(f=>({...f,models:e.target.value}))} placeholder="gpt-4, gpt-3.5-turbo"/></div>
            </div>
            <div style="display:flex;gap:8px;margin-top:12px">
              <button type="submit" class="btn">${editing?'Update':'Add'} Provider</button>
              <button type="button" class="btn btn-outline" onClick=${()=>setShowForm(false)}>Cancel</button>
            </div>
          </form>
        </div>`}
      <div class="card">
        <div class="tbl-wrap"><table>
          <thead><tr><th>Name</th><th>Base URL</th><th>Models</th><th>Status</th><th>Actions</th></tr></thead>
          <tbody>
            ${providers.length===0 && html`<tr><td colspan="5" class="empty">No providers configured</td></tr>`}
              ${providers.map(p=>html`
              <tr key=${p.name}>
              <td style="cursor:pointer" onClick=${()=>setExpandedProvider(expandedProvider===p.name?null:p.name)}>
                ${expandedProvider===p.name?'▾':'▸'} ${esc(p.name)}</td>
              <td><code>${esc(p.base_url||'—')}</code></td><td>${(p.models||[]).length}</td>
              <td><div class="toggle-row"><div class="toggle ${p.enabled?'on':''}" onClick=${()=>toggle(p.name,p.enabled)}></div><span style="font-size:12px">${p.enabled?'Enabled':'Disabled'}</span></div></td>
              <td class="actions">
                <button class="btn btn-sm btn-ghost" onClick=${()=>openEdit(p)}>Edit</button>
                <button class="btn btn-sm btn-outline" onClick=${()=>health(p.name)}>Health</button>
                <button class="btn btn-sm btn-danger" onClick=${()=>remove(p.name)}>Remove</button>
              </td>
              </tr>
              ${expandedProvider===p.name && html`<tr key=${p.name+'-models'}><td colspan="5"><div class="key-expand">
                ${(p.models||[]).length===0 ? html`<div class="empty">No models configured</div>`
                  : html`<div style="display:flex;flex-wrap:wrap;gap:6px">${(p.models||[]).map(m=>html`
                    <span key=${m} style="background:var(--accent);padding:4px 10px;border-radius:var(--radius);font-size:12px">${esc(m)}</span>`)}</div>`}
              </div></td></tr>`}
              `)}
          </tbody>
        </table></div>
      </div>
    </div>`;
}
