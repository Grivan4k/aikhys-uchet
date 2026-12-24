// Интерфейс настольного приложения «Ай Хыс». Все данные приходят из команд Rust через api().

const S = { user: null, page: 'sale', refs: {}, sale: { id: null, number: null, lines: [], msg: null, dirty: false }, intake: null };
const newSale = () => ({ id: null, number: null, lines: [], msg: null, dirty: false });

const $ = (sel, root = document) => root.querySelector(sel);
const esc = (v) => String(v ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
const today = () => new Date().toLocaleDateString('sv-SE');
const monthStart = () => today().slice(0, 8) + '01';
const ru = (d) => (d ? d.slice(0, 10).split('-').reverse().join('.') + (d.length > 10 ? ' ' + d.slice(11, 16) : '') : '');

function rub(kop) {
  const neg = kop < 0; kop = Math.abs(kop);
  const r = String(Math.floor(kop / 100)).replace(/\B(?=(\d{3})+(?!\d))/g, ' ');
  return (neg ? '-' : '') + r + ',' + String(kop % 100).padStart(2, '0');
}
const pct = (bp) => (bp % 100 === 0 ? String(bp / 100) : String(bp / 100).replace('.', ','));

async function call(method, args, okText) {
  try {
    const r = await api(method, args);
    if (okText) flash(okText);
    return r;
  } catch (e) {
    flash(String(e), true);
    throw e;
  }
}

// Обработчик кнопки, внутри которого call() уже показал ошибку: исключение дальше не передается
const act = (fn) => (e) => Promise.resolve(fn(e)).catch(() => {});

function flash(text, error) {
  const box = $('#modal #flash') || $('#flash');
  if (!box) return;
  box.className = error ? 'msg err' : 'ok-msg';
  box.textContent = text;
  box.hidden = false;
  clearTimeout(flash.t);
  if (!error) flash.t = setTimeout(() => (box.hidden = true), 4000);
}

async function ref(table) {
  if (!S.refs[table]) S.refs[table] = await api('refs.list', { table });
  return S.refs[table];
}
const options = (list, sel) => list.map((r) => `<option value="${r.id}" ${r.id == sel ? 'selected' : ''}>${esc(r.name)}</option>`).join('');

// ---------- модальное окно ----------
function modal(html) {
  $('#modal').innerHTML = `<div class="modal-back"><div class="modal" role="dialog">${html}</div></div>`;
  const first = $('#modal input, #modal select, #modal button');
  if (first) first.focus();
}
const closeModal = () => ($('#modal').innerHTML = '');

// ---------- печать ----------
function printHtml(html) {
  $('#print').innerHTML = html;
  setTimeout(() => window.print(), 50);
}

function tagsHtml(items) {
  return `<div class="tags">${items.map((it) => `
    <div class="tag-print"><div>Ай Хыс</div><div class="t-name">${esc(it.name)}</div>
    <div class="t-price">${esc(it.price)} ₽</div>${barcodeSvg(it.inventory_no)}<div>${esc(it.inventory_no)}</div></div>`).join('')}</div>`;
}

function receiptHtml(d) {
  return `<h3>Квитанция о приеме изделий на комиссию № ${esc(d.number)} от ${ru(d.date)}</h3>
    <p>Комиссионер: магазин «Ай Хыс». Комитент: ${esc(d.master.last_name)} ${esc(d.master.first_name)} ${esc(d.master.middle_name || '')}.
    Договор № ${esc(d.contract?.number)} от ${ru(d.contract?.signed_on)}, вознаграждение комиссионера ${esc(d.contract?.commission)} %.</p>
    <table><tr><th>№</th><th>Инв. номер</th><th>Изделие</th><th>Кол.</th><th>Цена мастера, ₽</th></tr>
    ${d.lines.map((l, i) => `<tr><td>${i + 1}</td><td>${esc(l.inventory_no)}</td><td>${esc(l.name)}${l.metal ? `, ${esc(l.metal)} ${l.fineness}, ${(l.weight_mg / 1000).toString().replace('.', ',')} г` : ''}</td><td>${l.quantity}</td><td>${esc(l.price)}</td></tr>`).join('')}
    </table><p>Итого по цене мастера: ${esc(d.total)} ₽</p>
    <p>Изделия сдал: ____________ &nbsp;&nbsp;&nbsp; Изделия принял: ____________</p>`;
}

// ---------- запуск ----------
async function start() {
  if (await api('setup.needed')) return renderSetup();
  S.user = await api('auth.me');
  if (!S.user) return renderLogin();
  renderShell();
}

function renderSetup() {
  $('#root').innerHTML = `<div style="display:grid;place-items:center;min-height:100vh"><div class="panel" style="width:420px;padding:20px 22px">
    <h1>Первый запуск</h1><p class="muted">Создайте учетную запись администратора. Пароль не короче 8 символов.</p>
    <div class="form" style="grid-template-columns:110px 1fr">
      <label for="s-last">Фамилия</label><input id="s-last"><label for="s-first">Имя</label><input id="s-first">
      <label for="s-login">Логин</label><input id="s-login"><label for="s-pass">Пароль</label><input id="s-pass" type="password"></div>
    <div id="flash" hidden></div>
    <div class="row-actions"><button class="primary" id="s-go">Создать</button></div></div></div>`;
  $('#s-go').onclick = act(async () => {
    await call('setup.create_admin', { last_name: $('#s-last').value, first_name: $('#s-first').value, login: $('#s-login').value, password: $('#s-pass').value, role_id: 1 });
    renderLogin();
  });
}

function renderLogin() {
  $('#root').innerHTML = `<div style="display:grid;place-items:center;min-height:100vh"><form class="panel" id="login" style="width:340px;padding:20px 22px">
    <h1 style="margin-bottom:4px">Ай Хыс</h1><div class="muted" style="margin-bottom:16px">Учет комиссионной торговли</div>
    <div class="form" style="grid-template-columns:70px 1fr"><label for="l-login">Логин</label><input id="l-login" autocomplete="username">
    <label for="l-pass">Пароль</label><input id="l-pass" type="password" autocomplete="current-password"></div>
    <div id="flash" hidden style="margin-top:12px"></div>
    <div style="margin-top:14px;display:flex;justify-content:flex-end"><button class="primary">Войти</button></div></form></div>`;
  $('#l-login').focus();
  $('#login').onsubmit = async (e) => {
    e.preventDefault();
    try {
      S.user = await api('auth.login', { login: $('#l-login').value, password: $('#l-pass').value });
      renderShell();
    } catch (err) {
      flash(String(err), true);
      $('#l-pass').value = '';
    }
  };
}

const MENU = [
  ['Работа'], ['sale', 'Продажа'], ['intake', 'Прием на комиссию'], ['items', 'Изделия'], ['journal', 'Документы'],
  ['Справочники'], ['masters', 'Мастера'], ['refs', 'Категории и материалы'],
  ['Расчеты'], ['debts', 'Задолженность и выплаты'], ['reports', 'Отчеты'],
  ['Сервис'], ['users', 'Пользователи', true], ['backup', 'Резервная копия', true], ['mobile', 'Мобильное приложение'],
];

function renderShell() {
  const admin = S.user.role_id === 1;
  const nav = MENU.filter((m) => !m[2] || admin).map((m) => (m.length === 1
    ? `<div class="sec">${m[0]}</div>`
    : `<a data-page="${m[0]}" class="${S.page === m[0] ? 'on' : ''}" tabindex="0">${m[1]}</a>`)).join('');
  $('#root').innerHTML = `<div class="app"><aside class="side"><div class="brand">Ай Хыс<small>учет комиссионной торговли</small></div>${nav}
    <div class="user">${esc(S.user.role)}: ${esc(S.user.last_name)} ${esc(S.user.first_name[0])}.<button id="logout">Выйти</button></div></aside>
    <main><div id="flash" hidden></div><div id="page"></div></main></div>`;
  document.querySelectorAll('.side a').forEach((a) => {
    a.onclick = () => go(a.dataset.page);
    a.onkeydown = (e) => e.key === 'Enter' && go(a.dataset.page);
  });
  const logout = async () => { await api('auth.logout'); S.user = null; S.sale = newSale(); S.intake = null; renderLogin(); };
  $('#logout').onclick = () => (dirty() ? askSave(logout) : logout());
  go(S.page);
}

// Есть ли в открытой форме изменения, которые не записаны в базу
// S.form – открытая карточка справочника (мастер), у нее своя функция сохранения
const dirty = () => (S.page === 'sale' && S.sale.dirty && S.sale.lines.length > 0) || (S.page === 'intake' && S.intake && S.intake.dirty)
  || !!(S.form && S.form.dirty);

function go(page) {
  if (page !== S.page && dirty()) return askSave(() => go2(page));
  go2(page);
}

// «Сохранить изменения?»: Да – записать документ без проведения, Нет – не сохранять, Отмена – остаться в форме
function askSave(next) {
  const card = S.form && S.form.dirty;
  modal(`<h2>Сохранить изменения?</h2><p>${card ? `Изменения в форме «${esc(S.form.title)}» не сохранены.`
    : `Документ в форме «${S.page === 'sale' ? 'Продажа' : 'Прием на комиссию'}» не записан.
    «Да» записывает его без проведения, документ можно будет открыть из журнала.`}</p><div id="flash" hidden></div>
    <div class="row-actions"><button id="q-cancel">Отмена</button><button id="q-no">Нет</button><button class="primary" id="q-yes">Да</button></div>`);
  $('#q-cancel').onclick = closeModal;
  $('#q-no').onclick = () => {
    if (card) S.form = null; else if (S.page === 'sale') S.sale = newSale(); else S.intake = null;
    closeModal(); next();
  };
  $('#q-yes').onclick = act(async () => {
    if (card) { await S.form.save(); S.form = null; closeModal(); await next(); flash('Сохранено'); return; }
    const sale = S.page === 'sale';
    const doc = sale ? await saveSale() : await saveIntake();
    closeModal();
    await next();
    // переход на другую страницу скрывает сообщения, поэтому подтверждение показывается после него
    flash(`${sale ? 'Продажа' : 'Прием'} ${doc.number} записан${sale ? 'а' : ''} без проведения`);
  });
}

function go2(page) {
  S.page = page;
  S.form = null;
  $('#page').onchange = null;
  $('#page').oninput = null;
  document.querySelectorAll('.side a').forEach((a) => a.classList.toggle('on', a.dataset.page === page));
  $('#flash').hidden = true;
  closeModal();
  PAGES[page]().catch((e) => flash(String(e), true));
}

// ---------- Продажа ----------
async function pageSale() {
  const pm = await ref('payment_method');
  const [rem, day] = await Promise.all([api('reports.reminders'), api('reports.day')]);
  const s = S.sale;
  const tot = s.lines.reduce((a, l) => ({ sum: a.sum + l.sum_kop, c: a.c + l.commission_kop, m: a.m + l.master_kop }), { sum: 0, c: 0, m: 0 });
  $('#page').innerHTML = `
  <div class="bar"><h1 class="grow" style="margin:0">Продажа</h1><span class="tag">${s.id ? `черновик ${esc(s.number)}` : 'новый документ'}</span></div>
  <div class="grid2" style="grid-template-columns:minmax(0,1fr) 280px"><div>
    <div class="bar"><input class="scan" id="scan" placeholder="Штрихкод, инвентарный номер или название" autocomplete="off"><button id="find">Найти</button><span class="hint">F2 – поиск по названию</span></div>
    ${s.msg ? `<div class="msg err">${esc(s.msg)}</div>` : ''}
    <table><thead><tr><th class="n">№</th><th>Инв. номер</th><th>Изделие</th><th>Мастер</th><th class="n">Кол.</th><th class="n">Цена, ₽</th><th class="n">Вознагр., %</th><th class="n">Вознагр., ₽</th><th class="n">Мастеру, ₽</th><th></th></tr></thead>
    <tbody>${s.lines.map((l, i) => `<tr><td class="n">${i + 1}</td><td>${esc(l.item.inventory_no)}</td><td>${esc(l.item.name)}</td><td>${esc(l.item.master)}</td>
      <td class="n">${l.quantity}</td><td class="n">${esc(l.item.price)}</td><td class="n">${pct(l.item.commission_bp)}</td><td class="n">${rub(l.commission_kop)}</td><td class="n">${rub(l.master_kop)}</td>
      <td><button data-del="${i}" title="Удалить строку">×</button></td></tr>`).join('') || '<tr><td colspan="10" class="muted">Отсканируйте изделие</td></tr>'}</tbody></table>
    <div class="panel" style="margin-top:12px;display:flex;justify-content:space-between;align-items:flex-end">
      <div class="form" style="grid-template-columns:110px 180px"><label for="pm">Оплата</label><select id="pm">${options(pm, s.payment_method_id || 2)}</select></div>
      <div class="totals"><span>Итого:</span><b class="sum-big">${rub(tot.sum)} ₽</b><span class="muted">вознаграждение магазина:</span><b class="muted">${rub(tot.c)} ₽</b><span class="muted">мастерам:</span><b class="muted">${rub(tot.m)} ₽</b></div></div>
    <div class="bar" style="justify-content:flex-end"><button id="clear">Очистить</button><button id="save" ${s.lines.length ? '' : 'disabled'}>Записать</button><button class="primary" id="post" ${s.lines.length ? '' : 'disabled'}>Провести (F9)</button></div>
  </div><div>
    <div class="panel"><h2>Напоминания</h2><ul class="list" style="padding-left:18px;margin:0">
      ${rem.without_uin ? `<li><span class="tag warn">УИН</span> ${rem.without_uin} укр. из драгметалла без УИН</li>` : ''}
      ${rem.stale_items ? `<li><span class="tag warn">${rem.stale_days} дней</span> ${rem.stale_items} изд. в продаже дольше ${rem.stale_days} дней</li>` : ''}
      ${rem.masters_with_debt ? `<li><span class="tag">выплаты</span> ${rem.masters_with_debt} мастерам начислено ${esc(rem.debt_total)} ₽</li>` : ''}
      ${!rem.without_uin && !rem.stale_items && !rem.masters_with_debt ? '<li class="muted">Напоминаний нет</li>' : ''}</ul></div>
    <div class="panel"><h2>Сегодня</h2><div style="display:grid;grid-template-columns:1fr auto;gap:4px">
      <span class="muted">Чеков</span><b>${day.checks}</b><span class="muted">Выручка</span><b>${rub(day.total_kop)} ₽</b>
      <span class="muted">Наличные</span><span>${rub(day.cash_kop)} ₽</span><span class="muted">Карта</span><span>${rub(day.card_kop)} ₽</span></div></div>
  </div></div>`;
  const scan = $('#scan');
  scan.focus();
  const add = async () => {
    const code = scan.value.trim();
    if (!code) return;
    scan.value = '';
    try {
      let item;
      if (/^\d+$/.test(code)) item = await api('items.by_barcode', { code: code.padStart(6, '0') });
      else {
        const found = await api('items.search', { query: code, only_available: true });
        if (found.length !== 1) return pickItem(found, code);
        item = found[0];
      }
      await addSaleItem(item.id);
    } catch (e) {
      s.msg = String(e);
      pageSale();
    }
  };
  scan.onkeydown = (e) => { if (e.key === 'Enter') add(); };
  $('#find').onclick = add;
  document.querySelectorAll('[data-del]').forEach((b) => (b.onclick = () => { s.lines.splice(+b.dataset.del, 1); s.msg = null; s.dirty = true; pageSale(); }));
  $('#pm').onchange = () => { s.payment_method_id = +$('#pm').value; s.dirty = true; };
  $('#clear').onclick = () => { S.sale = s.id ? { ...newSale(), id: s.id, number: s.number, dirty: true } : newSale(); pageSale(); };
  $('#save').onclick = act(async () => { await saveSale(); pageSale(); });
  $('#post').onclick = postSale;
}

async function addSaleItem(itemId) {
  const s = S.sale;
  const have = s.lines.find((l) => l.item.id === itemId);
  const qty = (have ? have.quantity : 0) + 1;
  try {
    const p = await api('sale.preview', { item_id: itemId, quantity: qty });
    if (have) Object.assign(have, p); else s.lines.push(p);
    s.msg = null;
    s.dirty = true;
  } catch (e) {
    const it = await api('items.card', { id: itemId }).catch(() => null);
    s.msg = it ? `Изделие ${it.item.inventory_no} «${it.item.name}» нельзя продать: ${e}` : String(e);
  }
  pageSale();
}

async function openSaleDraft(id) {
  const f = await api('sale.form', { id });
  const s = { ...newSale(), id, number: (await api('sale.get', { id })).number, payment_method_id: f.payment_method_id };
  const errors = [];
  for (const l of f.lines) {
    const it = await api('items.card', { id: l.item_id });
    try { s.lines.push(await api('sale.preview', { item_id: l.item_id, quantity: l.quantity })); } catch (e) {
      // строка без проверки: показать ее можно, провести – нет
      const item = it.item;
      s.lines.push({ item, quantity: l.quantity, sum_kop: item.price_kop * l.quantity, commission_kop: 0, master_kop: 0, bad: true });
      errors.push(`${item.inventory_no} «${item.name}»: ${e}`);
    }
  }
  s.msg = errors.length ? 'Нельзя провести: ' + errors.join('; ') : null;
  S.sale = s;
  go2('sale');
}

function pickItem(list, text) {
  if (!list.length) { S.sale.msg = `По запросу «${text}» изделий в продаже нет`; return pageSale(); }
  modal(`<h2>Выберите изделие</h2><table class="mini"><tr><th>Инв. номер</th><th>Изделие</th><th>Мастер</th><th class="n">Цена</th><th class="n">Остаток</th></tr>
    ${list.map((i) => `<tr class="click" data-id="${i.id}"><td>${esc(i.inventory_no)}</td><td>${esc(i.name)}</td><td>${esc(i.master)}</td><td class="n">${esc(i.price)}</td><td class="n">${i.available}</td></tr>`).join('')}</table>
    <div class="row-actions"><button id="m-close">Отмена</button></div>`);
  document.querySelectorAll('#modal tr.click').forEach((tr) => (tr.onclick = () => { closeModal(); addSaleItem(+tr.dataset.id); }));
  $('#m-close').onclick = closeModal;
}

const saleArgs = () => ({ id: S.sale.id, payment_method_id: +($('#pm')?.value || S.sale.payment_method_id || 2),
  lines: S.sale.lines.map((l) => ({ item_id: l.item.id, quantity: l.quantity })) });

// Записать продажу без проведения: остатки не меняются, документ можно провести позже
async function saveSale() {
  const doc = await call('sale.save', saleArgs());
  S.sale = newSale();
  flash(`Продажа ${doc.number} записана без проведения`);
  return doc;
}

async function postSale() {
  const s = S.sale;
  if (!s.lines.length) return;
  try {
    const doc = await api('sale.post', saleArgs());
    S.sale = newSale();
    await pageSale();
    flash(`Продажа ${doc.number} проведена на сумму ${doc.total} ₽`);
    printHtml(`<h3>Товарный чек № ${esc(doc.number)} от ${ru(doc.date)}</h3><p>Магазин «Ай Хыс». Оплата: ${esc(doc.payment)}</p>
      <table><tr><th>№</th><th>Изделие</th><th>Кол.</th><th>Цена</th><th>Сумма</th></tr>${doc.lines.map((l) => `<tr><td>${l.line_no}</td><td>${esc(l.name)}</td><td>${l.quantity}</td><td>${l.price}</td><td>${l.sum}</td></tr>`).join('')}</table>
      <p><b>Итого: ${doc.total} ₽</b></p><p>Товар продан по договору комиссии. Продавец: ${esc(S.user.last_name)}</p>`);
  } catch (e) {
    s.msg = String(e);
    pageSale();
  }
}

// ---------- Прием на комиссию ----------
const emptyLine = () => ({ name: '', category_id: '', material_id: '', price: '', quantity: 1, jewelry: null });

async function pageIntake() {
  const [cats, mats, masters] = await Promise.all([ref('category'), ref('material'), api('masters.list', {})]);
  if (!S.intake) S.intake = { id: null, number: null, master_id: '', lines: [emptyLine()], sel: 0, dirty: false };
  const d = S.intake;
  const m = masters.find((x) => x.master.id == d.master_id);
  const contract = m?.contract;
  $('#page').innerHTML = `
  <div class="bar"><h1 class="grow" style="margin:0">Прием на комиссию</h1><span class="tag">${d.id ? `черновик ${esc(d.number)}` : 'новый документ'}</span></div>
  <div class="panel form" style="grid-template-columns:90px 340px 80px 1fr"><label for="i-master">Мастер</label>
    <select id="i-master"><option value="">– выберите –</option>${masters.map((x) => `<option value="${x.master.id}" ${x.master.id == d.master_id ? 'selected' : ''}>${esc(x.master.last_name)} ${esc(x.master.first_name)} ${esc(x.master.middle_name || '')}</option>`).join('')}</select>
    <label>Договор</label><div>${contract ? `№ ${esc(contract.number)} от ${ru(contract.signed_on)}, ${esc(contract.commission)} %` : (d.master_id ? `<span class="tag warn">нет действующего договора</span>${S.user.role_id === 1 ? ' <button id="i-contract">Оформить договор</button>' : ' – обратитесь к администратору'}` : '<span class="muted">–</span>')}</div></div>
  <table class="lines"><thead><tr><th class="n">№</th><th>Наименование</th><th style="width:170px">Категория</th><th style="width:150px">Материал</th><th class="n" style="width:70px">Кол.</th><th class="n" style="width:120px">Цена мастера, ₽</th><th style="width:110px">Украшение</th><th></th></tr></thead>
  <tbody>${d.lines.map((l, i) => `<tr class="${i === d.sel ? 'sel' : ''}" data-row="${i}"><td class="n">${i + 1}</td>
    <td><input data-f="name" value="${esc(l.name)}" maxlength="100"></td>
    <td><select data-f="category_id"><option value=""></option>${options(cats, l.category_id)}</select></td>
    <td><select data-f="material_id"><option value=""></option>${options(mats, l.material_id)}</select></td>
    <td><input data-f="quantity" class="num" value="${l.quantity}"></td><td><input data-f="price" class="num" value="${esc(l.price)}"></td>
    <td><label><input type="checkbox" data-f="jew" ${l.jewelry ? 'checked' : ''}> да</label></td>
    <td><button data-del="${i}" title="Удалить строку">×</button></td></tr>`).join('')}</tbody></table>
  <div id="jew-panel"></div>
  <div class="bar" style="justify-content:flex-end;margin-top:12px"><button id="add-line">Добавить изделие</button><button id="add-cat">Новая категория или материал</button>
    <button id="i-save" ${contract ? '' : 'disabled'}>Записать</button><button class="primary" id="i-post" ${contract ? '' : 'disabled'}>Провести и напечатать квитанцию</button></div>`;
  $('#i-master').onchange = (e) => { d.master_id = e.target.value; d.dirty = true; pageIntake(); };
  if ($('#i-contract')) $('#i-contract').onclick = () => { const id = +d.master_id; go('masters'); setTimeout(() => masterCard(id), 0); };
  $('#page').onchange = () => (d.dirty = true);
  document.querySelectorAll('tr[data-row]').forEach((tr) => {
    const i = +tr.dataset.row;
    tr.onclick = (e) => { if (d.sel !== i && e.target.tagName !== 'BUTTON') { d.sel = i; renderJewelry(); document.querySelectorAll('tr[data-row]').forEach((t) => t.classList.toggle('sel', +t.dataset.row === i)); } };
    tr.querySelectorAll('[data-f]').forEach((inp) => {
      inp.onchange = () => {
        const f = inp.dataset.f;
        if (f === 'jew') { d.lines[i].jewelry = inp.checked ? { kind_id: 1, size: '', precious: null, inserts: [] } : null; d.sel = i; renderJewelry(); return; }
        d.lines[i][f] = f === 'quantity' ? parseInt(inp.value, 10) || 0 : inp.value;
      };
    });
  });
  document.querySelectorAll('[data-del]').forEach((b) => (b.onclick = () => { d.lines.splice(+b.dataset.del, 1); if (!d.lines.length) d.lines.push(emptyLine()); d.sel = 0; d.dirty = true; pageIntake(); }));
  $('#add-line').onclick = () => { d.lines.push(emptyLine()); d.sel = d.lines.length - 1; d.dirty = true; pageIntake(); };
  $('#add-cat').onclick = addRefDialog;
  $('#i-post').onclick = act(postIntake);
  $('#i-save').onclick = act(async () => { await saveIntake(); pageIntake(); });
  renderJewelry();
}

async function renderJewelry() {
  const d = S.intake;
  const l = d.lines[d.sel];
  const box = $('#jew-panel');
  if (!l || !l.jewelry) { box.innerHTML = ''; return; }
  const [kinds, metals, ins] = await Promise.all([ref('jewelry_kind'), ref('metal'), ref('insert_kind')]);
  const j = l.jewelry;
  const p = j.precious;
  box.innerHTML = `<div class="panel" style="margin-top:12px"><h2>Характеристики украшения (строка ${d.sel + 1})</h2>
    <div class="form" style="grid-template-columns:110px 200px 110px 200px">
      <label>Вид</label><select data-j="kind_id">${options(kinds, j.kind_id)}</select><label>Размер</label><input data-j="size" value="${esc(j.size || '')}">
      <label>Драгметалл</label><label><input type="checkbox" data-j="has_p" ${p ? 'checked' : ''}> металл с пробой</label><span></span><span></span>
      ${p ? `<label>Металл</label><select data-p="metal_id">${options(metals, p.metal_id)}</select><label>Проба</label><input data-p="fineness" value="${p.fineness}">
      <label>Масса, г</label><input data-p="weight" value="${esc(p.weight)}"><label>УИН</label><input data-p="uin" value="${esc(p.uin || '')}" placeholder="с бирки ГИИС ДМДК, можно позже">` : ''}
    </div>
    <h2 style="margin-top:12px">Вставки</h2><table class="mini" style="width:560px"><tr><th>Вид вставки</th><th class="n">Кол.</th><th class="n">Масса, г</th><th></th></tr>
    ${j.inserts.map((x, k) => `<tr><td><select data-ins="${k}" data-k="insert_kind_id">${options(ins, x.insert_kind_id)}</select></td><td><input data-ins="${k}" data-k="quantity" class="num" value="${x.quantity}"></td>
      <td><input data-ins="${k}" data-k="weight" class="num" value="${esc(x.weight || '')}"></td><td><button data-insdel="${k}">×</button></td></tr>`).join('')}</table>
    <div class="bar" style="margin-top:8px"><button id="ins-add" ${ins.length ? '' : 'disabled'}>Добавить вставку</button></div></div>`;
  box.querySelectorAll('[data-j]').forEach((el) => (el.onchange = () => {
    if (el.dataset.j === 'has_p') { j.precious = el.checked ? { metal_id: 1, fineness: 925, weight: '', uin: '' } : null; renderJewelry(); return; }
    j[el.dataset.j] = el.dataset.j === 'kind_id' ? +el.value : el.value;
  }));
  box.querySelectorAll('[data-p]').forEach((el) => (el.onchange = () => {
    const k = el.dataset.p; p[k] = k === 'metal_id' || k === 'fineness' ? parseInt(el.value, 10) || 0 : el.value;
  }));
  box.querySelectorAll('[data-ins]').forEach((el) => (el.onchange = () => {
    const x = j.inserts[+el.dataset.ins]; const k = el.dataset.k; x[k] = k === 'weight' ? el.value : parseInt(el.value, 10) || 0;
  }));
  box.querySelectorAll('[data-insdel]').forEach((b) => (b.onclick = () => { j.inserts.splice(+b.dataset.insdel, 1); renderJewelry(); }));
  $('#ins-add').onclick = () => { j.inserts.push({ insert_kind_id: ins[0].id, quantity: 1, weight: '' }); renderJewelry(); };
}

async function intakeArgs() {
  const d = S.intake;
  const masters = await api('masters.list', {});
  const m = masters.find((x) => x.master.id == d.master_id);
  if (!m || !m.contract) { flash('Выберите мастера с действующим договором', true); throw new Error('нет договора'); }
  const lines = d.lines.filter((l) => l.name.trim() || l.price).map((l) => ({
    name: l.name, category_id: +l.category_id || 0, material_id: +l.material_id || 0, price: String(l.price), quantity: +l.quantity, description: null,
    jewelry: l.jewelry && { kind_id: +l.jewelry.kind_id, size: l.jewelry.size || null, inserts: l.jewelry.inserts.map((x) => ({ ...x, weight: x.weight || null })),
      precious: l.jewelry.precious && { ...l.jewelry.precious, uin: l.jewelry.precious.uin || null } },
  }));
  if (lines.some((l) => !l.category_id || !l.material_id)) { flash('Укажите категорию и материал в каждой строке', true); throw new Error('строки'); }
  return { id: d.id, contract_id: m.contract.id, doc_date: today(), lines };
}

// Записать прием без проведения: изделия не поступают в продажу, документ можно изменить и провести позже
async function saveIntake() {
  const doc = await call('intake.save', await intakeArgs());
  S.intake = null;
  flash(`Прием ${doc.number} записан без проведения`);
  return doc;
}

async function openIntakeDraft(id) {
  const f = await api('intake.form', { id });
  const doc = await api('intake.get', { id });
  S.intake = {
    id, number: doc.number, master_id: String(f.master_id), sel: 0, dirty: false,
    lines: f.doc.lines.map((l) => ({ ...l, category_id: String(l.category_id), material_id: String(l.material_id),
      jewelry: l.jewelry && { ...l.jewelry, size: l.jewelry.size || '', precious: l.jewelry.precious && { ...l.jewelry.precious, uin: l.jewelry.precious.uin || '' },
        inserts: l.jewelry.inserts.map((x) => ({ ...x, weight: x.weight || '' })) } })),
  };
  go2('intake');
}

async function postIntake() {
  const doc = await call('intake.post', await intakeArgs());
  S.intake = null;
  await pageIntake();
  flash(`Прием ${doc.number} проведен: ${doc.lines.length} изд. на сумму ${doc.total} ₽`);
  printHtml(receiptHtml(doc) + '<div style="break-before:page"></div>' + tagsHtml(doc.lines));
}

function addRefDialog() {
  modal(`<h2>Новая запись справочника</h2><div class="form"><label>Справочник</label><select id="r-t"><option value="category">Категории</option><option value="material">Материалы</option><option value="insert_kind">Виды вставок</option></select>
    <label>Наименование</label><input id="r-n" maxlength="60"></div><div id="flash" hidden></div>
    <div class="row-actions"><button id="m-close">Отмена</button><button class="primary" id="r-ok">Добавить</button></div>`);
  $('#m-close').onclick = closeModal;
  $('#r-ok').onclick = act(async () => {
    const t = $('#r-t').value;
    await call('refs.add', { table: t, name: $('#r-n').value });
    delete S.refs[t];
    closeModal();
    PAGES[S.page]();
  });
}

// ---------- Изделия ----------
async function pageItems() {
  const [st, cats] = await Promise.all([ref('item_status'), ref('category')]);
  const f = S.itemFilter || (S.itemFilter = { query: '', status_id: 1, category_id: null });
  const list = await api('items.search', f);
  $('#page').innerHTML = `<h1>Изделия</h1>
  <div class="bar"><input id="f-q" placeholder="Название или инвентарный номер" value="${esc(f.query)}" style="width:280px">
    <select id="f-st"><option value="">Все состояния</option>${options(st, f.status_id)}</select>
    <select id="f-cat"><option value="">Все категории</option>${options(cats, f.category_id)}</select><button id="f-go">Найти</button>
    <span class="grow"></span><span class="muted">Найдено: ${list.length}</span></div>
  <table><thead><tr><th>Инв. номер</th><th>Изделие</th><th>Категория</th><th>Мастер</th><th class="n">Остаток</th><th class="n">Цена, ₽</th><th>Состояние</th><th>Принято</th></tr></thead>
  <tbody>${list.map((i) => `<tr class="click" data-id="${i.id}"><td>${esc(i.inventory_no)}</td><td>${esc(i.name)}${i.is_precious && !i.uin ? ' <span class="tag warn">нет УИН</span>' : ''}</td><td>${esc(i.category)}</td><td>${esc(i.master)}</td>
    <td class="n">${i.available}</td><td class="n">${esc(i.price)}</td><td>${esc(i.status)}</td><td>${ru(i.intake_date)}</td></tr>`).join('')}</tbody></table>`;
  const run = () => { S.itemFilter = { query: $('#f-q').value, status_id: +$('#f-st').value || null, category_id: +$('#f-cat').value || null }; pageItems(); };
  $('#f-go').onclick = run;
  $('#f-q').onkeydown = (e) => e.key === 'Enter' && run();
  document.querySelectorAll('tr.click').forEach((tr) => (tr.onclick = () => itemCard(+tr.dataset.id)));
}

async function itemCard(id) {
  const { item: i, prices } = await api('items.card', { id });
  const admin = S.user.role_id === 1;
  const onSale = i.status_id === 1 && i.available > 0;
  modal(`<h2>${esc(i.inventory_no)} · ${esc(i.name)}</h2>
    <div style="display:grid;grid-template-columns:160px 1fr;gap:4px 10px">
      <span class="muted">Мастер</span><span>${esc(i.master)} (вознаграждение ${pct(i.commission_bp)} %)</span>
      <span class="muted">Категория, материал</span><span>${esc(i.category)}, ${esc(i.material)}</span>
      <span class="muted">Цена мастера</span><b>${esc(i.price)} ₽</b>
      <span class="muted">Состояние</span><span>${esc(i.status)}, остаток ${i.available} из ${i.quantity}</span>
      <span class="muted">Прием</span><span>${esc(i.intake_number)} от ${ru(i.intake_date)}</span>
      ${i.jewelry_kind ? `<span class="muted">Украшение</span><span>${esc(i.jewelry_kind)}${i.size ? ', размер ' + esc(i.size) : ''}</span>` : ''}
      ${i.is_precious ? `<span class="muted">Драгметалл</span><span>${esc(i.metal)} ${i.fineness}, ${(i.weight_mg / 1000).toString().replace('.', ',')} г</span>
        <span class="muted">УИН</span><span>${i.uin ? esc(i.uin) : '<span class="tag warn">не указан – продажа запрещена</span>'}</span>` : ''}
      ${i.inserts.length ? `<span class="muted">Вставки</span><span>${i.inserts.map((x) => `${esc(x.kind)} – ${x.quantity} шт.`).join('; ')}</span>` : ''}
    </div>
    ${prices.length ? `<h2 style="margin-top:12px">История цены</h2><table class="mini"><tr><th>Дата</th><th class="n">Было</th><th class="n">Стало</th><th>Основание</th></tr>${prices.map((p) => `<tr><td>${ru(p.doc_date)}</td><td class="n">${p.old_price}</td><td class="n">${p.new_price}</td><td>${esc(p.reason)}</td></tr>`).join('')}</table>` : ''}
    <div id="flash" hidden style="margin-top:10px"></div>
    <div class="row-actions">
      ${i.is_precious ? '<button id="c-uin">Указать УИН</button>' : ''}
      ${onSale ? '<button id="c-price">Изменить цену</button><button id="c-ret">Вернуть мастеру</button>' : ''}
      ${onSale && admin ? '<button id="c-off">Списать</button>' : ''}
      <button id="c-tag">Напечатать ценник</button><button id="m-close">Закрыть</button></div>`);
  $('#m-close').onclick = closeModal;
  $('#c-tag').onclick = () => printHtml(tagsHtml([i]));
  const ask = (title, fields, run) => {
    modal(`<h2>${title}</h2><div class="form">${fields.map((f) => `<label for="a-${f[0]}">${f[1]}</label><input id="a-${f[0]}" value="${esc(f[2] || '')}">`).join('')}</div>
      <div id="flash" hidden style="margin-top:10px"></div><div class="row-actions"><button id="a-no">Отмена</button><button class="primary" id="a-ok">Провести</button></div>`);
    $('#a-no').onclick = () => itemCard(id);
    $('#a-ok').onclick = async () => {
      const v = Object.fromEntries(fields.map((f) => [f[0], $('#a-' + f[0]).value]));
      try { await run(v); itemCard(id); if (S.page === 'items') pageItems(); } catch (e) { flash(String(e), true); }
    };
  };
  if ($('#c-uin')) $('#c-uin').onclick = () => ask('УИН ГИИС ДМДК', [['uin', 'УИН', i.uin]], (v) => api('items.set_uin', { id, uin: v.uin }));
  if ($('#c-price')) $('#c-price').onclick = () => ask('Изменение цены по заявлению мастера', [['price', 'Новая цена, ₽'], ['reason', 'Основание', `Заявление мастера от ${ru(today())}`]],
    (v) => api('items.change_price', { id, price: v.price, reason: v.reason }));
  if ($('#c-ret')) $('#c-ret').onclick = () => ask('Возврат мастеру', [['qty', 'Количество', String(i.available)]], async (v) => {
    const r = await api('returns.master', { master_id: i.master_id, doc_date: '', lines: [{ item_id: id, quantity: parseInt(v.qty, 10) || 0 }] });
    printHtml(`<h3>Акт возврата изделий № ${esc(r.number)} от ${ru(today())}</h3><p>Мастеру ${esc(i.master)} возвращено: ${esc(i.inventory_no)} «${esc(i.name)}», ${esc(v.qty)} шт.</p><p>Передал: ____________ &nbsp; Получил: ____________</p>`);
  });
  if ($('#c-off')) $('#c-off').onclick = () => ask('Списание изделия', [['qty', 'Количество', '1'], ['reason', 'Причина', 'Порча']],
    (v) => api('writeoff.post', { item_id: id, quantity: parseInt(v.qty, 10) || 0, reason: v.reason, doc_date: '' }));
}

// ---------- Мастера ----------
async function pageMasters() {
  const q = S.masterQuery || '';
  const list = await api('masters.list', { query: q, archived: !!S.masterArchived });
  const admin = S.user.role_id === 1;
  $('#page').innerHTML = `<h1>Мастера</h1>
  <div class="bar"><input id="m-q" placeholder="Фамилия или телефон" value="${esc(q)}" style="width:260px"><button id="m-go">Найти</button>
    <label><input type="checkbox" id="m-arch" ${S.masterArchived ? 'checked' : ''}> показать архивных</label><span class="grow"></span>
    ${admin ? '<button class="primary" id="m-new">Новый мастер</button>' : ''}</div>
  <table><thead><tr><th>Мастер</th><th>Телефон</th><th>Статус</th><th>Договор</th><th class="n">Долг, ₽</th></tr></thead>
  <tbody>${list.map((x) => `<tr class="click" data-id="${x.master.id}"><td>${esc(x.master.last_name)} ${esc(x.master.first_name)} ${esc(x.master.middle_name || '')}${x.master.is_archived ? ' <span class="tag">архив</span>' : ''}</td>
    <td>${esc(x.master.phone)}</td><td>${esc(x.master.status)}</td><td>${x.contract ? `№ ${esc(x.contract.number)}, ${esc(x.contract.commission)} %` : '<span class="tag warn">нет</span>'}</td><td class="n">${x.debt}</td></tr>`).join('')}</tbody></table>`;
  const run = () => { S.masterQuery = $('#m-q').value; S.masterArchived = $('#m-arch').checked; pageMasters(); };
  $('#m-go').onclick = run;
  $('#m-arch').onchange = run;
  $('#m-q').onkeydown = (e) => e.key === 'Enter' && run();
  if ($('#m-new')) $('#m-new').onclick = () => masterCard(null);
  document.querySelectorAll('tr.click').forEach((tr) => (tr.onclick = () => masterCard(+tr.dataset.id)));
}

async function masterCard(id) {
  const [st, pm] = await Promise.all([ref('master_status'), ref('payout_method')]);
  const x = id ? await api('masters.get', { id }) : { master: { status_id: 1, payout_method_id: 1 }, contracts: [], on_sale: 0, sold: 0, debt: '0,00', debt_kop: 0 };
  const m = x.master;
  const admin = S.user.role_id === 1;
  const dis = admin ? '' : 'disabled';
  $('#page').innerHTML = `<h1>${id ? `Мастер: ${esc(m.last_name)} ${esc(m.first_name)} ${esc(m.middle_name || '')}` : 'Новый мастер'}</h1>
  <div class="grid2"><div class="panel form">
    <label for="m-last">Фамилия</label><input id="m-last" value="${esc(m.last_name)}" ${dis}><label for="m-first">Имя</label><input id="m-first" value="${esc(m.first_name)}" ${dis}>
    <label for="m-mid">Отчество</label><input id="m-mid" value="${esc(m.middle_name)}" ${dis}><label for="m-phone">Телефон</label><input id="m-phone" value="${esc(m.phone)}" ${dis}>
    <label for="m-st">Статус</label><select id="m-st" ${dis}>${options(st, m.status_id)}</select><label for="m-inn">ИНН</label><input id="m-inn" value="${esc(m.inn)}" ${dis}>
    <label for="m-pm">Способ выплаты</label><select id="m-pm" ${dis}>${options(pm, m.payout_method_id)}</select>
    <label for="m-note">Примечание</label><textarea id="m-note" rows="2" ${dis}>${esc(m.note)}</textarea></div>
  <div>${id ? `<div class="panel"><h2>Договоры</h2><table class="mini"><tr><th>Номер</th><th>Дата</th><th class="n">Вознагр., %</th><th>Действует</th></tr>
      ${x.contracts.map((c) => `<tr><td>${esc(c.number)}</td><td>${ru(c.signed_on)}</td><td class="n">${esc(c.commission)}</td><td>${c.is_active ? '<span class="tag ok">да</span>' : 'нет'}</td></tr>`).join('') || '<tr><td colspan="4" class="muted">Договоров нет</td></tr>'}</table>
      ${admin ? '<div class="bar" style="margin:8px 0 0"><button id="c-new">Новый договор</button></div>' : ''}</div>
    <div class="panel"><h2>Расчеты</h2><div style="display:grid;grid-template-columns:1fr auto;gap:4px"><span class="muted">Изделий в продаже</span><b>${x.on_sale}</b>
      <span class="muted">Продано за все время, шт.</span><b>${x.sold}</b><span class="muted">Начислено к выплате</span><b>${x.debt} ₽</b></div>
      <div class="bar" style="margin:10px 0 0;justify-content:flex-end"><button id="m-rep">Отчет комиссионера</button>${admin ? `<button class="primary" id="m-pay" ${x.debt_kop > 0 ? '' : 'disabled'}>Выплатить</button>` : ''}</div></div>` : ''}</div></div>
  <div class="bar" style="justify-content:flex-end"><button id="m-back">К списку</button>${admin && id ? `<button id="m-arch">${m.is_archived ? 'Вернуть из архива' : 'В архив'}</button>` : ''}${admin ? '<button class="primary" id="m-save">Сохранить</button>' : ''}</div>`;
  const form = { title: 'Карточка мастера', dirty: false, save: async () => {
    const data = { last_name: $('#m-last').value, first_name: $('#m-first').value, middle_name: $('#m-mid').value, phone: $('#m-phone').value,
      inn: $('#m-inn').value, status_id: +$('#m-st').value, payout_method_id: +$('#m-pm').value, note: $('#m-note').value };
    const nid = await call('masters.save', { id, data });
    form.dirty = false;
    return nid;
  } };
  S.form = admin ? form : null;
  const panel = $('#page .panel.form');
  if (admin) panel.oninput = panel.onchange = () => (form.dirty = true);
  $('#m-back').onclick = () => (dirty() ? askSave(pageMasters) : pageMasters());
  if ($('#m-save')) $('#m-save').onclick = act(async () => {
    const nid = await form.save();
    flash('Сохранено');
    masterCard(nid);
  });
  if ($('#m-arch')) $('#m-arch').onclick = act(async () => { await call('masters.archive', { id, archived: !m.is_archived }); pageMasters(); });
  if ($('#c-new')) $('#c-new').onclick = () => {
    modal(`<h2>Новый договор комиссии</h2><div class="form"><label>Номер</label><input id="c-num"><label>Дата</label><input id="c-date" type="date" value="${today()}">
      <label>Вознаграждение, %</label><input id="c-pct"></div><div id="flash" hidden style="margin-top:10px"></div>
      <p class="hint">Прежний договор мастера перестанет действовать. Уже проданные изделия остаются с прежним процентом.</p>
      <div class="row-actions"><button id="m-close">Отмена</button><button class="primary" id="c-ok">Сохранить</button></div>`);
    $('#m-close').onclick = closeModal;
    $('#c-ok').onclick = async () => {
      try { await api('contracts.add', { master_id: id, number: $('#c-num').value, signed_on: $('#c-date').value, commission: $('#c-pct').value }); closeModal(); masterCard(id); } catch (e) { flash(String(e), true); }
    };
  };
  if ($('#m-rep')) $('#m-rep').onclick = () => commissionDialog(id);
  if ($('#m-pay')) $('#m-pay').onclick = () => payoutDialog(id, `${m.last_name} ${m.first_name[0]}.`, x.debt, () => masterCard(id));
}

function commissionDialog(id) {
  modal(`<h2>Отчет комиссионера</h2><div class="form"><label>С</label><input id="r-from" type="date" value="${monthStart()}"><label>По</label><input id="r-to" type="date" value="${today()}"></div>
    <div class="row-actions"><button id="m-close">Отмена</button><button class="primary" id="r-ok">Сформировать и напечатать</button></div>`);
  $('#m-close').onclick = closeModal;
  $('#r-ok').onclick = act(async () => {
    const r = await call('reports.commission', { master_id: id, from: $('#r-from').value, to: $('#r-to').value });
    closeModal();
    printHtml(`<h3>Отчет комиссионера за период с ${ru(r.from)} по ${ru(r.to)}</h3><p>Комиссионер: магазин «Ай Хыс». Комитент: ${esc(r.master)}</p>
      <p>Задолженность на начало периода: ${r.debt_start} руб.</p>
      <table><tr><th>Дата</th><th>Документ</th><th>Инв. номер</th><th>Изделие</th><th>Кол.</th><th>Цена</th><th>Сумма</th><th>Вознаграждение</th><th>Комитенту</th></tr>
      ${r.lines.map((l) => `<tr><td>${ru(l.date)}</td><td>${esc(l.document)}</td><td>${esc(l.inventory_no)}</td><td>${esc(l.name)}</td><td>${l.quantity}</td><td>${l.price}</td><td>${l.sum}</td><td>${l.commission}</td><td>${l.master_amount}</td></tr>`).join('')}</table>
      <p>Выручка: ${r.revenue} руб. Вознаграждение комиссионера: ${r.commission} руб. Начислено комитенту: ${r.accrued} руб. Выплачено: ${r.paid} руб.</p>
      <p><b>Задолженность на конец периода: ${r.debt_end} руб.</b></p><p>Комиссионер: ____________ &nbsp; Комитент: ____________</p>`);
  });
}

async function payoutDialog(masterId, name, debt, after) {
  const pm = await ref('payout_method');
  modal(`<h2>Выплата мастеру ${esc(name)}</h2><p>Долг магазина: <b>${debt} ₽</b></p>
    <div class="form"><label for="p-sum">Сумма, ₽</label><input id="p-sum" value="${debt}"><label for="p-pm">Способ</label><select id="p-pm">${options(pm, 2)}</select></div>
    <div id="flash" hidden style="margin-top:10px"></div>
    <div class="row-actions"><button id="m-close">Отмена</button><button class="primary" id="p-ok">Провести выплату</button></div>`);
  $('#m-close').onclick = closeModal;
  $('#p-ok').onclick = async () => {
    try {
      const r = await api('payout.post', { master_id: masterId, amount: $('#p-sum').value, payout_method_id: +$('#p-pm').value, doc_date: '' });
      closeModal(); await after(); flash(`Выплата ${r.number} проведена`);
    } catch (e) { flash(String(e), true); }
  };
}

// ---------- Задолженность ----------
async function pageDebts() {
  const p = S.debtPeriod || (S.debtPeriod = { from: monthStart(), to: today() });
  const rows = await api('reports.debts', p);
  const sum = (k) => rows.reduce((a, r) => a + r[k], 0);
  const admin = S.user.role_id === 1;
  $('#page').innerHTML = `<h1>Задолженность перед мастерами</h1>
  <div class="bar"><label class="muted" for="d-from">Период</label><input id="d-from" type="date" value="${p.from}">–<input id="d-to" type="date" value="${p.to}"><button id="d-go">Сформировать</button>
    <span class="grow"></span><button id="d-print">Печать</button><button id="d-csv">Экспорт в CSV</button></div>
  <table><thead><tr><th>Мастер</th><th class="n">Продано, шт.</th><th class="n">Выручка, ₽</th><th class="n">Вознаграждение, ₽</th><th class="n">Начислено, ₽</th><th class="n">Выплачено, ₽</th><th class="n">Долг, ₽</th>${admin ? '<th></th>' : ''}</tr></thead>
  <tbody>${rows.map((r) => `<tr><td>${esc(r.master)}</td><td class="n">${r.sold_qty}</td><td class="n">${rub(r.revenue_kop)}</td><td class="n">${rub(r.commission_kop)}</td><td class="n">${rub(r.accrued_kop)}</td><td class="n">${rub(r.paid_kop)}</td><td class="n"><b>${rub(r.debt_kop)}</b></td>
    ${admin ? `<td>${r.debt_kop > 0 ? `<button data-pay="${r.master_id}" data-name="${esc(r.master)}" data-debt="${rub(r.debt_kop)}">Выплатить</button>` : ''}</td>` : ''}</tr>`).join('')}
  <tr><th>Итого</th><th class="n">${sum('sold_qty')}</th><th class="n">${rub(sum('revenue_kop'))}</th><th class="n">${rub(sum('commission_kop'))}</th><th class="n">${rub(sum('accrued_kop'))}</th><th class="n">${rub(sum('paid_kop'))}</th><th class="n">${rub(sum('debt_kop'))}</th>${admin ? '<th></th>' : ''}</tr></tbody></table>
  <p class="hint">Столбцы «Продано» – «Выплачено» показывают движение за период, «Долг» – задолженность на конец периода.</p>`;
  $('#d-go').onclick = () => { S.debtPeriod = { from: $('#d-from').value, to: $('#d-to').value }; pageDebts(); };
  $('#d-print').onclick = () => printHtml(`<h3>Задолженность перед мастерами с ${ru(p.from)} по ${ru(p.to)}</h3>` + $('#page table').outerHTML.replace(/<button[^>]*>Выплатить<\/button>/g, ''));
  $('#d-csv').onclick = () => {
    const lines = [['Мастер', 'Продано', 'Выручка', 'Вознаграждение', 'Начислено', 'Выплачено', 'Долг'].join(';'),
      ...rows.map((r) => [r.master, r.sold_qty, rub(r.revenue_kop), rub(r.commission_kop), rub(r.accrued_kop), rub(r.paid_kop), rub(r.debt_kop)].join(';'))];
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob(['\ufeff' + lines.join('\r\n')], { type: 'text/csv' }));
    a.download = `zadolzhennost_${p.to}.csv`;
    a.click();
  };
  document.querySelectorAll('[data-pay]').forEach((b) => (b.onclick = () => payoutDialog(+b.dataset.pay, b.dataset.name, b.dataset.debt, pageDebts)));
}

// ---------- Журнал документов ----------
const KINDS = [['', 'Все документы'], ['intake', 'Прием на комиссию'], ['sale', 'Продажа'], ['customer_return', 'Возврат от покупателя'], ['master_return', 'Возврат мастеру'], ['write_off', 'Списание'], ['payout', 'Выплата мастеру']];

async function pageJournal() {
  const f = S.journal || (S.journal = { kind: '', from: monthStart(), to: today(), master_id: null });
  const [rows, masters] = await Promise.all([api('journal.list', f), api('masters.list', { archived: true })]);
  const admin = S.user.role_id === 1;
  const own = (k) => admin || k === 'sale' || k === 'intake';
  $('#page').innerHTML = `<h1>Журнал документов</h1>
  <div class="bar"><select id="j-kind">${KINDS.map((k) => `<option value="${k[0]}" ${k[0] === f.kind ? 'selected' : ''}>${k[1]}</option>`).join('')}</select>
    <input id="j-from" type="date" value="${f.from}">–<input id="j-to" type="date" value="${f.to}">
    <select id="j-master"><option value="">Все мастера</option>${masters.map((x) => `<option value="${x.master.id}" ${x.master.id === f.master_id ? 'selected' : ''}>${esc(x.master.last_name)} ${esc(x.master.first_name)}</option>`).join('')}</select>
    <button id="j-go">Показать</button></div>
  <table><thead><tr><th>Дата</th><th>Номер</th><th>Вид</th><th>Содержание</th><th>Проведен</th><th></th></tr></thead>
  <tbody>${rows.map((r) => `<tr class="click" data-kind="${r.kind}" data-id="${r.id}" data-posted="${r.posted ? 1 : 0}"><td>${ru(r.date)}</td><td>${esc(r.number)}</td><td>${esc(r.kind_name)}</td><td>${esc(r.info)}</td>
    <td>${r.posted ? '<span class="tag ok">да</span>' : '<span class="tag">нет</span>'}</td>
    <td>${r.posted ? (admin ? `<button data-unpost="${r.kind}:${r.id}">Отменить проведение</button>` : '')
      : (own(r.kind) ? `<button data-repost="${r.kind}:${r.id}">Провести</button><button data-delete="${r.kind}:${r.id}">Удалить</button>` : '')}</td></tr>`).join('') || '<tr><td colspan="6" class="muted">Документов нет</td></tr>'}</tbody></table>
  <p class="hint">Двойной щелчок открывает документ. Проведенный документ открывается только для просмотра; записанные без проведения продажа и прием открываются в форме для изменения.</p>`;
  $('#j-go').onclick = () => { S.journal = { kind: $('#j-kind').value, from: $('#j-from').value, to: $('#j-to').value, master_id: +$('#j-master').value || null }; pageJournal(); };
  document.querySelectorAll('[data-repost]').forEach((b) => (b.onclick = act(async (e) => {
    e.stopPropagation();
    const [kind, id] = b.dataset.repost.split(':');
    await call('docs.repost', { kind, id: +id }, 'Документ проведен');
    pageJournal();
  })));
  document.querySelectorAll('[data-delete]').forEach((b) => (b.onclick = act(async (e) => {
    e.stopPropagation();
    const [kind, id] = b.dataset.delete.split(':');
    if (!confirm('Удалить непроведенный документ? Восстановить его будет нельзя.')) return;
    await call('docs.delete', { kind, id: +id }, 'Документ удален');
    pageJournal();
  })));
  document.querySelectorAll('[data-unpost]').forEach((b) => (b.onclick = act(async (e) => {
    e.stopPropagation();
    const [kind, id] = b.dataset.unpost.split(':');
    if (!confirm('Отменить проведение документа? Остатки и расчеты будут пересчитаны.')) return;
    await call('docs.unpost', { kind, id: +id }, 'Проведение отменено');
    pageJournal();
  })));
  document.querySelectorAll('tr.click').forEach((tr) => (tr.ondblclick = () => {
    const posted = tr.dataset.posted === '1';
    openDoc(tr.dataset.kind, +tr.dataset.id, posted, tr);
  }));
}

async function openDoc(kind, id, posted, tr) {
  // черновик продажи или приема открывается в форме для изменения
  if (!posted && (kind === 'sale' || kind === 'intake')) {
    if (dirty()) return askSave(() => (kind === 'sale' ? openSaleDraft(id) : openIntakeDraft(id)));
    return kind === 'sale' ? openSaleDraft(id) : openIntakeDraft(id);
  }
  if (kind === 'intake') {
    const d = await api('intake.get', { id });
    modal(`<h2>Прием ${esc(d.number)} от ${ru(d.date)}</h2>${receiptHtml(d).replace(/<h3>.*?<\/h3>/, '')}
      <div class="row-actions"><button id="m-close">Закрыть</button><button id="d-tags">Ценники</button><button class="primary" id="d-print">Квитанция</button></div>`);
    $('#d-print').onclick = () => printHtml(receiptHtml(d));
    $('#d-tags').onclick = () => printHtml(tagsHtml(d.lines));
  } else if (kind === 'sale') {
    const d = await api('sale.get', { id });
    modal(`<h2>Продажа ${esc(d.number)} от ${ru(d.date)}</h2><p>Оплата: ${esc(d.payment)}. Итого ${d.total} ₽${d.posted ? '' : ' (не проведена)'}</p>
      <table class="mini"><tr><th>№</th><th>Изделие</th><th class="n">Продано</th><th class="n">Возвращено</th><th class="n">Сумма</th><th class="n">Вернуть</th></tr>
      ${d.lines.map((l) => `<tr><td>${l.line_no}</td><td>${esc(l.inventory_no)} ${esc(l.name)}</td><td class="n">${l.quantity}</td><td class="n">${l.returned}</td><td class="n">${l.sum}</td>
        <td><input class="num" style="width:60px" data-line="${l.id}" value="0" ${d.posted && l.quantity > l.returned ? '' : 'disabled'}></td></tr>`).join('')}</table>
      <div class="form" style="margin-top:10px"><label for="r-reason">Причина возврата</label><input id="r-reason"></div><div id="flash" hidden style="margin-top:10px"></div>
      <div class="row-actions"><button id="m-close">Закрыть</button><button class="primary" id="r-ok" ${d.posted ? '' : 'disabled'}>Оформить возврат</button></div>`);
    $('#r-ok').onclick = async () => {
      const lines = [...document.querySelectorAll('[data-line]')].map((i) => ({ sale_line_id: +i.dataset.line, quantity: parseInt(i.value, 10) || 0 })).filter((l) => l.quantity);
      try { const r = await api('returns.customer', { reason: $('#r-reason').value, doc_date: '', lines }); closeModal(); flash(`Возврат ${r.number} проведен`); pageJournal(); } catch (e) { flash(String(e), true); }
    };
  } else {
    const c = tr ? [...tr.cells].map((x) => x.innerText) : [];
    modal(`<h2>${esc(c[2] || 'Документ')} ${esc(c[1] || '')} от ${esc(c[0] || '')}</h2>
      <div class="form"><label>Содержание</label><div>${esc(c[3] || '')}</div><label>Проведен</label><div>${posted ? 'да' : 'нет'}</div></div>
      <p class="hint">Документ открыт только для просмотра. Чтобы изменить проведенный документ, отмените проведение и оформите новый.</p>
      <div class="row-actions"><button id="m-close">Закрыть</button></div>`);
  }
  $('#m-close').onclick = closeModal;
}

// ---------- Отчеты ----------
async function pageReports() {
  const p = S.salesPeriod || (S.salesPeriod = { from: today(), to: today() });
  const [stock, byMaster, sales] = await Promise.all([api('reports.stock'), api('reports.stock_masters'), api('reports.sales', p)]);
  const period = p.from === p.to ? ru(p.from) : `${ru(p.from)} – ${ru(p.to)}`;
  $('#page').innerHTML = `<h1>Отчеты</h1><div class="grid2">
  <div><div class="panel"><h2>Остатки по категориям</h2><table class="mini"><tr><th>Категория</th><th class="n">Позиций</th><th class="n">Штук</th><th class="n">На сумму, ₽</th></tr>
    ${stock.map((r) => `<tr><td>${esc(r.category)}</td><td class="n">${r.items}</td><td class="n">${r.pieces}</td><td class="n">${r.sum}</td></tr>`).join('')}</table></div>
  <div class="panel"><h2>Остатки по мастерам</h2><table class="mini"><tr><th>Мастер</th><th class="n">Позиций</th><th class="n">Штук</th><th class="n">На сумму, ₽</th></tr>
    ${byMaster.map((r) => `<tr><td>${esc(r.master)}</td><td class="n">${r.items}</td><td class="n">${r.pieces}</td><td class="n">${r.sum}</td></tr>`).join('')}</table></div></div>
  <div class="panel" id="sales-panel"><h2>Продажи за ${period}</h2>
    <div class="bar"><input id="s-from" type="date" value="${p.from}">–<input id="s-to" type="date" value="${p.to}"><button id="s-go">Показать</button><button id="s-print">Печать</button></div>
    <p>Чеков: ${sales.checks}, выручка ${rub(sales.total_kop)} ₽ (наличные ${rub(sales.cash_kop)}, карта ${rub(sales.card_kop)})</p>
    <table class="mini"><tr><th>Дата</th><th>Время</th><th>Документ</th><th>Изделие</th><th class="n">Кол.</th><th class="n">Сумма, ₽</th></tr>
    ${sales.rows.map((r) => `<tr><td>${ru(r.day)}</td><td>${r.time}</td><td>${esc(r.number)}</td><td>${esc(r.item)}</td><td class="n">${r.quantity}</td><td class="n">${rub(r.sum_kop)}</td></tr>`).join('') || '<tr><td colspan="6" class="muted">Продаж нет</td></tr>'}</table></div></div>`;
  $('#s-go').onclick = () => { S.salesPeriod = { from: $('#s-from').value, to: $('#s-to').value }; pageReports(); };
  $('#s-print').onclick = () => printHtml(`<h3>Продажи за ${period}</h3>` + $('#sales-panel p').outerHTML + $('#sales-panel table').outerHTML);
}

// ---------- Справочники ----------
async function pageRefs() {
  const lists = await Promise.all(['category', 'material', 'insert_kind'].map((t) => { delete S.refs[t]; return ref(t); }));
  const titles = ['Категории изделий', 'Материалы', 'Виды вставок'];
  $('#page').innerHTML = `<h1>Категории и материалы</h1><div class="grid2" style="grid-template-columns:1fr 1fr 1fr">${lists.map((l, k) => `<div class="panel"><h2>${titles[k]}</h2>
    <ul class="list" style="padding-left:18px">${l.map((r) => `<li>${esc(r.name)}</li>`).join('')}</ul></div>`).join('')}</div>
    <div class="bar"><button class="primary" id="r-add">Добавить</button></div>`;
  $('#r-add').onclick = addRefDialog;
}

// ---------- Пользователи ----------
async function pageUsers() {
  const list = await api('users.list');
  $('#page').innerHTML = `<h1>Пользователи</h1><table><thead><tr><th>Логин</th><th>Фамилия, имя</th><th>Роль</th><th>Активен</th><th></th></tr></thead>
  <tbody>${list.map((u) => `<tr><td>${esc(u.login)}</td><td>${esc(u.last_name)} ${esc(u.first_name)}</td><td>${esc(u.role)}</td><td>${u.is_active ? 'да' : 'нет'}</td>
    <td><button data-act="${u.id}:${u.is_active ? 0 : 1}">${u.is_active ? 'Отключить' : 'Включить'}</button> <button data-pw="${u.id}">Сменить пароль</button></td></tr>`).join('')}</tbody></table>
  <div class="bar" style="margin-top:12px"><button class="primary" id="u-new">Новый пользователь</button></div>`;
  document.querySelectorAll('[data-act]').forEach((b) => (b.onclick = act(async () => { const [id, a] = b.dataset.act.split(':'); await call('users.set_active', { id: +id, active: a === '1' }); pageUsers(); })));
  document.querySelectorAll('[data-pw]').forEach((b) => (b.onclick = () => {
    modal(`<h2>Новый пароль</h2><div class="form"><label>Пароль</label><input id="u-pw" type="password"></div><div id="flash" hidden style="margin-top:10px"></div>
      <div class="row-actions"><button id="m-close">Отмена</button><button class="primary" id="u-ok">Сохранить</button></div>`);
    $('#m-close').onclick = closeModal;
    $('#u-ok').onclick = async () => { try { await api('users.set_password', { id: +b.dataset.pw, password: $('#u-pw').value }); closeModal(); flash('Пароль изменен'); } catch (e) { flash(String(e), true); } };
  }));
  $('#u-new').onclick = () => {
    modal(`<h2>Новый пользователь</h2><div class="form"><label>Фамилия</label><input id="n-last"><label>Имя</label><input id="n-first"><label>Логин</label><input id="n-login">
      <label>Пароль</label><input id="n-pw" type="password"><label>Роль</label><select id="n-role"><option value="2">Продавец</option><option value="1">Администратор</option></select></div>
      <div id="flash" hidden style="margin-top:10px"></div><div class="row-actions"><button id="m-close">Отмена</button><button class="primary" id="n-ok">Создать</button></div>`);
    $('#m-close').onclick = closeModal;
    $('#n-ok').onclick = async () => {
      try { await api('users.create', { last_name: $('#n-last').value, first_name: $('#n-first').value, login: $('#n-login').value, password: $('#n-pw').value, role_id: +$('#n-role').value }); closeModal(); pageUsers(); } catch (e) { flash(String(e), true); }
    };
  };
}

// ---------- Резервная копия и мобильное приложение ----------
async function pageBackup() {
  const dir = localStorage.getItem('backupDir') || '';
  $('#page').innerHTML = `<h1>Резервная копия</h1><div class="panel" style="max-width:640px">
    <p>Копия базы создается в выбранной папке, файл называется по дате и времени, например aikhys-2026-12-26_18-30.db. Работу с программой останавливать не нужно.</p>
    <div class="form"><label for="b-dir">Папка</label><input id="b-dir" value="${esc(dir)}" placeholder="например, D:\\Копии или /home/user/копии"></div>
    <div class="row-actions"><button class="primary" id="b-go">Создать копию</button></div></div>
  <div class="panel" style="max-width:640px"><h2>Восстановление из копии</h2>
    <p>Все данные программы будут заменены данными из копии. Перед заменой текущая база сохраняется в папке данных программы
    под именем aikhys-before-restore-<дата>.db. После восстановления нужно войти заново.</p>
    <div class="form"><label for="b-file">Файл копии</label><input id="b-file" placeholder="полный путь к файлу aikhys-….db"></div>
    <div class="row-actions"><button id="b-restore">Восстановить</button></div></div>`;
  $('#b-restore').onclick = act(async () => {
    if (!confirm('Заменить все данные программы данными из копии?')) return;
    const r = await call('backup.restore', { path: $('#b-file').value.trim() });
    S.user = null; S.sale = newSale(); S.intake = null;
    renderLogin();
    flash('База восстановлена. Прежние данные сохранены в файле ' + r.safety_copy);
  });
  $('#b-go').onclick = act(async () => {
    try { localStorage.setItem('backupDir', $('#b-dir').value); } catch (e) { /* хранилище может быть недоступно */ }
    const p = await call('backup.create', { dir: $('#b-dir').value });
    flash('Копия создана: ' + p);
  });
}

async function pageMobile() {
  const m = await api('mobile.info');
  $('#page').innerHTML = `<h1>Мобильное приложение</h1><div class="panel" style="max-width:560px">
    <p>Телефон продавца должен быть подключен к той же сети Wi-Fi, что и этот компьютер. В приложении на телефоне введите:</p>
    <div style="display:grid;grid-template-columns:120px 1fr;gap:6px;font-size:18px"><span class="muted">Адрес</span><b>${m.addresses.map((a) => `${a}:${m.port}`).join(', ')}</b>
    <span class="muted">Код</span><b>${esc(m.code)}</b></div>
    <p class="hint">С телефона можно только смотреть данные: изделия, остатки, продажи за день.</p>
    ${S.user.role_id === 1 ? '<div class="row-actions"><button id="mc-new">Сменить код</button></div>' : ''}</div>`;
  if ($('#mc-new')) $('#mc-new').onclick = act(async () => { await call('mobile.new_code', {}, 'Код изменен, на телефоне нужно ввести новый'); pageMobile(); });
}

const PAGES = { sale: pageSale, intake: pageIntake, items: pageItems, journal: pageJournal, masters: pageMasters, refs: pageRefs,
  debts: pageDebts, reports: pageReports, users: pageUsers, backup: pageBackup, mobile: pageMobile };

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && $('#modal').innerHTML) { closeModal(); return; }
  if (!S.user) return;
  if (e.key === 'F9' && S.page === 'sale' && !$('#modal').innerHTML) { e.preventDefault(); postSale(); }
  if (e.key === 'F2' && S.page === 'sale') { e.preventDefault(); const s = $('#scan'); if (s) { s.focus(); s.placeholder = 'Название изделия'; } }
});

start();
