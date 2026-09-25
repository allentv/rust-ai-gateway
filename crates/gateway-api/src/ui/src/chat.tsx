import { useState, useEffect, useRef } from 'preact/hooks';
import { apiFetch, apiJson } from './api.js';
import { esc } from './utils.js';
import styles from './chat.module.css';

interface Message {
  role: 'user' | 'assistant' | 'system';
  content: string;
  latency?: string;
  provider?: string;
  streaming?: boolean;
}

const PROVIDER_MAP: Record<string, string> = {
  gpt: 'OpenAI',
  claude: 'Anthropic',
  gemini: 'Google',
  llama: 'Meta',
  mistral: 'Mistral',
};

function renderMarkdown(content: string): string {
  if (typeof marked === 'undefined' || typeof DOMPurify === 'undefined') return esc(content);
  return DOMPurify.sanitize((marked as { parse: (s: string) => string }).parse(content));
}

export function Chat() {
  const [messages, setMessages] = useState<Message[]>([]);
  const [input, setInput] = useState('');
  const [model, setModel] = useState('');
  const [models, setModels] = useState<string[]>([]);
  const [isStreaming, setIsStreaming] = useState(false);
  const [usage, setUsage] = useState<Record<string, string> | null>(null);
  const [systemPrompt, setSystemPrompt] = useState('');
  const [temperature, setTemperature] = useState(1.0);
  const [maxTokens, setMaxTokens] = useState('');
  const messagesRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    apiJson<{ models?: string[]; data?: string[] }>('/v1/models')
      .then((data) => {
        const list = (data.models || data.data || []).map((m) =>
          typeof m === 'string' ? m : String(m),
        );
        setModels(list);
        if (list.length && !model) setModel(list[0]);
      })
      .catch(() => setModels(['gpt-3.5-turbo']));
  }, []);

  useEffect(() => {
    if (messagesRef.current) messagesRef.current.scrollTop = messagesRef.current.scrollHeight;
  }, [messages]);

  async function sendChat() {
    const text = input.trim();
    if (!text || isStreaming) return;
    setInput('');
    setUsage(null);
    const newMessages = [...messages, { role: 'user' as const, content: text }];
    setMessages(newMessages);
    setIsStreaming(true);

    const body: Record<string, unknown> = { model, messages: newMessages, stream: true };
    if (systemPrompt.trim())
      body.messages = [{ role: 'system', content: systemPrompt }, ...newMessages];
    if (temperature !== 1.0) body.temperature = temperature;
    if (maxTokens) body.max_tokens = parseInt(maxTokens, 10);

    try {
      const resp = await apiFetch('/v1/chat/completions', {
        method: 'POST',
        body: JSON.stringify(body),
      });
      if (!resp.ok) {
        const err = await resp.json().catch(() => ({}));
        throw new Error(err.error || err.message || 'Request failed');
      }
      const reader = resp.body!.getReader();
      const decoder = new TextDecoder();
      let fullText = '',
        buffer = '';
      const startTime = Date.now();

      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split('\n');
        buffer = lines.pop()!;
        for (const line of lines) {
          if (!line.trim().startsWith('data:')) continue;
          const data = line.trim().slice(5).trim();
          if (data === '[DONE]') break;
          try {
            const delta = JSON.parse(data).choices?.[0]?.delta;
            if (delta?.content) {
              fullText += delta.content;
              setMessages((prev) => [
                ...prev.slice(0, -1),
                { role: 'assistant', content: fullText, streaming: true },
              ]);
            }
          } catch {
            /* skip malformed */
          }
        }
      }

      const latency = ((Date.now() - startTime) / 1000).toFixed(1);
      const provider =
        Object.entries(PROVIDER_MAP).find(([k]) => model.toLowerCase().startsWith(k))?.[1] ||
        'Unknown';
      setMessages((prev) => [
        ...prev.slice(0, -1),
        { role: 'assistant', content: fullText, latency, provider },
      ]);

      const hdr = (name: string) => resp.headers.get('x-tributary-' + name);
      if (hdr('usage-input-tokens') || hdr('usage-output-tokens')) {
        setUsage({
          input: hdr('usage-input-tokens') || '0',
          output: hdr('usage-output-tokens') || '0',
          total: hdr('usage-total-tokens') || '0',
          cost: hdr('cost-micros') || '0',
        });
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : 'Stream failed';
      setMessages((prev) => [...prev, { role: 'system', content: 'Error: ' + msg }]);
    } finally {
      setIsStreaming(false);
    }
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      sendChat();
    }
  }

  return (
    <div class={styles.wrap}>
      <div class={styles.modelBar}>
        <label>Model:</label>
        <select value={model} onChange={(e) => setModel((e.target as HTMLSelectElement).value)}>
          {models.map((m) => (
            <option value={m}>{m}</option>
          ))}
        </select>
        <button
          class="btn btn-sm btn-outline"
          onClick={() => {
            setMessages([]);
            setUsage(null);
          }}
        >
          Clear Chat
        </button>
      </div>

      <div class="form-group">
        <label>System Prompt</label>
        <textarea
          value={systemPrompt}
          onInput={(e) => setSystemPrompt((e.target as HTMLTextAreaElement).value)}
          placeholder="Optional system prompt…"
          rows={2}
          style="resize:vertical;min-height:40px;font-size:13px"
        />
      </div>

      <div class={styles.paramBar}>
        <label>
          Temperature: {temperature}
          <input
            type="range"
            min={0}
            max={2}
            step={0.1}
            value={temperature}
            onInput={(e) => setTemperature(parseFloat((e.target as HTMLInputElement).value))}
          />
        </label>
        <label>
          Max Tokens:
          <input
            type="number"
            value={maxTokens}
            onInput={(e) => setMaxTokens((e.target as HTMLInputElement).value)}
            placeholder="auto"
            min={1}
            style="width:80px"
          />
        </label>
      </div>

      <div class={styles.messages} ref={messagesRef}>
        {messages.map((m, i) => (
          <div class={`msg ${m.role}`} key={i}>
            <div>
              <div class="label">
                {m.role === 'user' ? 'You' : m.role === 'system' ? 'System' : 'Assistant'}
              </div>
              <div
                class="bubble"
                dangerouslySetInnerHTML={{
                  __html: m.role === 'assistant' ? renderMarkdown(m.content) : esc(m.content),
                }}
              />
              {m.latency && (
                <div class="footer">
                  {m.provider && <span>Provider: {m.provider}</span>}
                  <span>Latency: {m.latency}s</span>
                </div>
              )}
            </div>
          </div>
        ))}
      </div>

      {usage && (
        <div class={styles.usageBar}>
          <span>
            Input: <span class="val">{usage.input}</span>
          </span>
          <span>
            Output: <span class="val">{usage.output}</span>
          </span>
          <span>
            Total: <span class="val">{usage.total}</span>
          </span>
          <span>
            Cost:{' '}
            <span class="val">
              {usage.cost && usage.cost !== '0'
                ? '$' + (parseInt(usage.cost) / 1e6).toFixed(6)
                : '—'}
            </span>
          </span>
        </div>
      )}

      <div class={styles.chatInput}>
        <textarea
          value={input}
          onInput={(e) => setInput((e.target as HTMLTextAreaElement).value)}
          onKeyDown={handleKeyDown}
          placeholder="Type a message…"
          rows={1}
        />
        <button class="btn" onClick={sendChat} disabled={isStreaming}>
          {isStreaming ? '…' : 'Send'}
        </button>
      </div>
    </div>
  );
}
