// Мобильный помощник продавца. Данные берутся с настольного приложения по локальной сети, только чтение.

const $ = (s) => document.querySelector(s);
const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const rub = (kop) => String(Math.floor(kop / 100)).replace(/\B(?=(\d{3})+(?!\d))/g, ' ') + (kop % 100 ? ',' + String(kop % 100).padStart(2, '0') : '');

const store = {
  get: (k) => { try { return localStorage.getItem(k) || ''; } catch (e) { return ''; } },
  set: (k, v) => { try { localStorage.setItem(k, v); } catch (e) { /* без сохранения настроек */ } },
};
const conn = { addr: store.get('addr'), code: store.get('code') };
let tab = 'find';
let lastQuery = null;

async function get(path) {
  let r;
  try {
    r = await fetch(`http://${conn.addr}${path}`, { headers: { 'x-key': conn.code } });
  } catch (e) {
    $('#status').textContent = 'нет связи';
    throw { offline: true, text: 'Нет связи с настольной программой. Проверьте, что телефон в той же сети Wi-Fi и программа на компьютере запущена.' };
  }
  $('#status').textContent = 'в сети';
  const body = await r.json().catch(() => ({}));
  if (r.status === 401) throw { text: 'Неверный код подключения' };
  if (!r.ok) throw { text: body.error || `Ошибка ${r.status}` };
  return body;
}

function show(html) { $('#main').innerHTML = html; }
function fail(e, retry) {
  show(`<div class="msg">${esc(e.text || e)}</div>${retry ? '<button class="big" id="retry">Повторить</button>' : ''}`);
  if (retry) $('#retry').onclick = retry;
}

function setTab(t) {
  tab = t;
  document.querySelectorAll('nav a').forEach((a) => a.classList.toggle('on', a.dataset.tab === t));
  ({ find: tabFind, sales: tabSales, stock: tabStock, setup: tabSetup })[t]();
}

// ---------- подключение ----------
function tabSetup(err) {
  $('#nav').hidden = !store.get('addr');
  show(`<h2>Подключение к магазину</h2><div class="card"><div class="form">
    <label for="addr">Адрес</label><input id="addr" inputmode="url" value="${esc(conn.addr)}" placeholder="192.168.1.20:8765">
    <label for="code">Код</label><input id="code" inputmode="numeric" value="${esc(conn.code)}"></div>
    <p class="hint">Адрес и код показаны в настольной программе: Сервис → Мобильное приложение.</p></div>
    ${err ? `<div class="msg">${esc(err)}</div>` : ''}<button class="big primary" id="go">Подключиться</button>`);
  $('#go').onclick = async () => {
    conn.addr = $('#addr').value.trim().replace(/^https?:\/\//, '');
    if (conn.addr && !conn.addr.includes(':')) conn.addr += ':8765';
    conn.code = $('#code').value.trim();
    try {
      await get('/api/ping');
      store.set('addr', conn.addr); store.set('code', conn.code);
      $('#nav').hidden = false;
      setTab('find');
    } catch (e) {
      tabSetup('Не удалось подключиться: ' + (e.text || e));
    }
  };
}

// ---------- поиск ----------
function cardHtml(i) {
  return `<div class="card"><div class="muted">${esc(i.inventory_no)} · ${esc(i.category)}</div><b>${esc(i.name)}</b>
    <div class="price">${rub(i.price_kop)} ₽</div><div class="kv">
    <span>Мастер</span><span>${esc(i.master)}</span>
    <span>Состояние</span><span><span class="tag ${i.status_id === 1 ? 'ok' : ''}">${esc(i.status.toLowerCase())}</span>${i.quantity > 1 ? `, осталось ${i.available} из ${i.quantity}` : ''}</span>
    ${i.is_precious ? `<span>Металл</span><span>${esc(i.metal.toLowerCase())} ${i.fineness}, ${String(i.weight_mg / 1000).replace('.', ',')} г</span><span>УИН</span><span>${i.uin ? 'есть' : 'не указан, продавать нельзя'}</span>` : ''}
    ${i.size ? `<span>Размер</span><span>${esc(i.size)}</span>` : ''}
    <span>Принято</span><span>${i.intake_date.split('-').reverse().join('.')}</span></div></div>`;
}

function tabFind() {
  show(`<button class="big primary" id="scan">Сканировать штрихкод</button>
    <input class="big" id="q" placeholder="Поиск по названию или номеру" enterkeyhint="search"><div id="res"></div>`);
  $('#scan').onclick = scan;
  $('#q').onkeydown = (e) => { if (e.key === 'Enter') find($('#q').value); };
  if (lastQuery) { $('#q').value = lastQuery; find(lastQuery); }
}

async function find(text) {
  text = text.trim();
  if (!text) return;
  lastQuery = text;
  const res = $('#res');
  try {
    if (/^\d+$/.test(text)) {
      res.innerHTML = cardHtml(await get(`/api/items?barcode=${encodeURIComponent(text.padStart(6, '0'))}`));
    } else {
      const list = await get(`/api/items?q=${encodeURIComponent(text)}`);
      res.innerHTML = list.length ? list.map(cardHtml).join('') : '<div class="muted">Ничего не найдено</div>';
    }
  } catch (e) {
    res.innerHTML = `<div class="msg">${esc(e.text || e)}</div>${e.offline ? '<button class="big" id="retry">Повторить</button>' : ''}`;
    if (e.offline) $('#retry').onclick = () => find(text);
  }
}

// Сканер камеры – плагин Tauri barcode-scanner (есть только в приложении на телефоне)
async function scan() {
  const invoke = window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke;
  if (!invoke) {
    $('#res').innerHTML = '<div class="msg">Сканер работает только в приложении на телефоне</div>';
    return;
  }
  try {
    let perm = await invoke('plugin:barcode-scanner|check_permissions');
    if (perm.camera !== 'granted') perm = await invoke('plugin:barcode-scanner|request_permissions');
    if (perm.camera !== 'granted') throw 'Нет разрешения на камеру';
    const opts = { windowed: false, formats: ['CODE_128', 'EAN_13'] };
    const r = await invoke('plugin:barcode-scanner|scan', opts);
    $('#q').value = r.content;
    find(r.content);
  } catch (e) {
    $('#res').innerHTML = `<div class="msg">${esc(e.text || e)}</div>`;
  }
}

// ---------- продажи и остатки ----------
async function tabSales() {
  try {
    const d = await get('/api/sales/today');
    show(`<h2>Продажи за ${d.date.split('-').reverse().join('.')}</h2><div class="card"><div class="kv">
      <span>Чеков</span><b>${d.checks}</b><span>Выручка</span><b>${rub(d.total_kop)} ₽</b><span>Наличные</span><span>${rub(d.cash_kop)} ₽</span><span>Карта</span><span>${rub(d.card_kop)} ₽</span></div></div>
      <table><tr><th>Время</th><th>Изделие</th><th class="n">Сумма</th></tr>${d.rows.map((r) => `<tr><td>${r.time}</td><td>${esc(r.item)}${r.quantity > 1 ? ' ×' + r.quantity : ''}</td><td class="n">${rub(r.sum_kop)}</td></tr>`).join('') || '<tr><td colspan="3" class="muted">Продаж пока нет</td></tr>'}</table>`);
  } catch (e) { fail(e, tabSales); }
}

async function tabStock() {
  try {
    const s = await get('/api/stock');
    show(`<h2>Остатки по категориям</h2><table><tr><th>Категория</th><th class="n">Штук</th><th class="n">Сумма, ₽</th></tr>
      ${s.map((r) => `<tr><td>${esc(r.category)}</td><td class="n">${r.pieces}</td><td class="n">${esc(r.sum)}</td></tr>`).join('')}</table>`);
  } catch (e) { fail(e, tabStock); }
}

document.querySelectorAll('nav a').forEach((a) => (a.onclick = (e) => { e.preventDefault(); setTab(a.dataset.tab); }));
if (conn.addr) { $('#nav').hidden = false; setTab('find'); } else { tabSetup(); }
