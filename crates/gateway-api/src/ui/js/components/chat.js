import { h } from 'https://esm.sh/preact@10.25.4';
import { useState, useEffect, useRef } from 'https://esm.sh/preact@10.25.4/hooks';
import htm from 'https://esm.sh/htm@3.1.1';
import { apiFetch, apiJson, esc } from '../api.js';
const html = htm.bind(h);

export function Chat() {
  const [messages, setMessages] = useState([]);
  const [input, setInput] = useState('');
  const [model, setModel] = useState('');
  const [models, setModels] = useState([]);
  const [isStreaming, setIsStreaming] = useState(false);
  const [usage, setUsage] = useState(null);
  const [systemPrompt, setSystemPrompt] = useState('');
  const [temperature, setTemperature] = useState(1.0);
  const [maxTokens, setMaxTokens] = useState('');
  const messagesRef = useRef(null);

  useEffect(() => {
    apiJson('/v1/models').then(data => {
      const list = (data.models || data.data || []).map(m => typeof m === 'string' ? m : m.id || m.name || m);
      setModels(list);
      if (list.length && !model) setModel(list[0]);
    }).catch(() => setModels(['gpt-3.5-turbo']));
  }, []);

  useEffect(() => {
    if (messagesRef.current) messagesRef.current.scrollTop = messagesRef.current.scrollHeight;
  }, [messages]);

  async function sendChat() {
    const text = input.trim();
    if (!text || isStreaming) return;
    setInput('');
    setUsage(null);
    const userMsg = { role: 'user', content: text };
    const newMessages = [...messages, userMsg];
    setMessages(newMessages);
    setIsStreaming(true);

    const body = { model, messages: newMessages, stream: true };
    if (systemPrompt.trim()) body.messages = [{ role: 'system', content: systemPrompt }, ...body.messages];
    if (temperature !== 1.0) body.temperature = temperature;
    if (maxTokens) body.max_tokens = parseInt(maxTokens, 10);

    try {
      const resp = await apiFetch('/v1/chat/completions', { method: 'POST', body: JSON.stringify(body) });
      if (!resp.ok) {
        const err = await resp.json().catch(() => ({}));
        throw new Error(err.error || err.message || 'Request failed');
      }
      const reader = resp.body.getReader();
      const decoder = new TextDecoder();
      let fullText = '', buffer = '';
      const startTime = Date.now();

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split('\n');
        buffer = lines.pop();
        for (const line of lines) {
          if (!line.trim().startsWith('data:')) continue;
          const data = line.trim().slice(5).trim();
          if (data === '[DONE]') break;
          try {
            const delta = JSON.parse(data).choices?.[0]?.delta;
            if (delta?.content) {
              fullText += delta.content;
              setMessages(prev => [...prev.slice(0, -1), { role: 'assistant', content: fullText, streaming: true }]);
            }
          } catch { /* skip */ }
        }
      }

      const latency = ((Date.now() - startTime) / 1000).toFixed(1);
      // Derive provider name from model prefix
      const providerMap = { 'gpt': 'OpenAI', 'claude': 'Anthropic', 'gemini': 'Google', 'llama': 'Meta', 'mistral': 'Mistral' };
      const provider = Object.entries(providerMap).find(([k]) => model.toLowerCase().startsWith(k))?.[1] || 'Unknown';
      setMessages(prev => [...prev.slice(0, -1), { role: 'assistant', content: fullText, latency, provider }]);

      const h = (name) => resp.headers.get('x-tributary-' + name);
      if (h('usage-input-tokens') || h('usage-output-tokens')) {
        setUsage({ input: h('usage-input-tokens') || '0', output: h('usage-output-tokens') || '0', total: h('usage-total-tokens') || '0', cost: h('cost-micros') });
      }
    } catch (err) {
      setMessages(prev => [...prev, { role: 'system', content: 'Error: ' + err.message }]);
    } finally {
      setIsStreaming(false);
    }
  }

  function handleKeyDown(e) {
    if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); sendChat(); }
  }

  return html`
    <div class="chat-wrap">
      <div class="model-bar">
        <label style="font-size:13px;color:var(--text-dim)">Model:</label>
        <select value=${model} onChange=${e => setModel(e.target.value)}>
          ${models.map(m => html`<option value=${m}>${m}</option>`)}
        </select>
        <button class="btn btn-sm btn-outline" onClick=${() => { setMessages([]); setUsage(null); }}>Clear Chat</button>
      </div>
      <div class="form-group">
        <label style="font-size:13px;color:var(--text-dim)">System Prompt</label>
        <textarea value=${systemPrompt} onInput=${e => setSystemPrompt(e.target.value)}
          placeholder="Optional system prompt…" rows="2" style="resize:vertical;min-height:40px;font-size:13px" />
      </div>
      <div class="param-bar">
        <label>Temperature: ${temperature}
          <input type="range" min="0" max="2" step="0.1" value=${temperature} onInput=${e => setTemperature(parseFloat(e.target.value))} />
        </label>
        <label>Max Tokens:
          <input type="number" value=${maxTokens} onInput=${e => setMaxTokens(e.target.value)} placeholder="auto" min="1" style="width:80px" />
        </label>
      </div>
      <div class="messages" ref=${messagesRef}>
        ${messages.map((m, i) => html`
          <div class="msg ${m.role}" key=${i}>
            <div>
              <div class="label">${m.role === 'user' ? 'You' : m.role === 'system' ? 'System' : 'Assistant'}</div>
              <div class="bubble" dangerouslySetInnerHTML=${{ __html: m.role === 'assistant' && typeof marked !== 'undefined' ? marked.parse(m.content) : esc(m.content) }}></div>
              ${m.latency && html`<div class="footer">
                ${m.provider && html`<span>Provider: ${m.provider}</span>`}
                <span>Latency: ${m.latency}s</span>
              </div>`}
            </div>
          </div>
        `)}
      </div>
      ${usage && html`
        <div class="usage-bar">
          <span>Input: <span class="val">${usage.input}</span></span>
          <span>Output: <span class="val">${usage.output}</span></span>
          <span>Total: <span class="val">${usage.total}</span></span>
          <span>Cost: <span class="val">${usage.cost && usage.cost !== '0' ? '$' + (parseInt(usage.cost) / 1e6).toFixed(6) : '—'}</span></span>
        </div>
      `}
      <div class="chat-input">
        <textarea value=${input} onInput=${e => setInput(e.target.value)} onKeyDown=${handleKeyDown}
          placeholder="Type a message…" rows="1" style="resize:none;min-height:48px;max-height:160px" />
        <button class="btn" onClick=${sendChat} disabled=${isStreaming}>${isStreaming ? '…' : 'Send'}</button>
      </div>
    </div>
  `;
}
