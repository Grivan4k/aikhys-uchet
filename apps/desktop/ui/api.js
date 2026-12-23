// Вызов команд. В приложении Tauri – через invoke, в браузере (режим разработки) – через /rpc.
async function api(method, args = {}) {
  if (window.__TAURI__) {
    return window.__TAURI__.core.invoke('rpc', { method, args });
  }
  const r = await fetch('/rpc', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ method, args }) });
  const j = await r.json();
  if (j.error !== undefined) throw j.error;
  return j.ok;
}
