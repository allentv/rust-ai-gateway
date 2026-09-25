let toastTimer: ReturnType<typeof setTimeout>;

export function toast(msg: string, type = 'info'): void {
  const el = document.getElementById('toast');
  if (!el) return;
  el.textContent = msg;
  el.className = type + ' show';
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (el.className = ''), 3000);
}
