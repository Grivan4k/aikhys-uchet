SIDE = [("Работа", None), ("Продажа", "sale"), ("Прием на комиссию", "intake"), ("Изделия", "items"),
        ("Документы", "docs"), ("Справочники", None), ("Мастера", "masters"), ("Категории и материалы", "refs"),
        ("Расчеты", None), ("Задолженность и выплаты", "payouts"), ("Отчеты", "reports"),
        ("Сервис", None), ("Пользователи", "users"), ("Резервная копия", "backup")]


def page(name, active, body, user="Продавец: Тодышева Л. В."):
    nav = []
    for t, k in SIDE:
        if k is None:
            nav.append('<div class="sec">%s</div>' % t)
        else:
            nav.append('<a href="#" class="%s">%s</a>' % ("on" if k == active else "", t))
    html = """<!DOCTYPE html><html lang="ru"><head><meta charset="utf-8"><link rel="stylesheet" href="style.css"><title>%s</title></head>
<body><div class="app"><aside class="side" style="position:relative"><div class="brand">Ай Хыс<small>учет комиссионной торговли</small></div>%s
<div class="user">%s</div></aside><main>%s</main></div></body></html>""" % (name, "".join(nav), user, body)
    open(name + ".html", "w", encoding="utf-8").write(html)


def mobile(name, body, tab):
    tabs = [("Поиск", "find"), ("Продажи", "sales"), ("Остатки", "stock")]
    nav = "".join('<a href="#" class="%s">%s</a>' % ("on" if k == tab else "", t) for t, k in tabs)
    html = """<!DOCTYPE html><html lang="ru"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><link rel="stylesheet" href="style.css"></head>
<body><div class="m"><header><span>Ай Хыс · помощник</span><span class="status">в сети</span></header><div class="body">%s</div><nav>%s</nav></div></body></html>""" % (body, nav)
    open(name + ".html", "w", encoding="utf-8").write(html)


# 1. Вход
open("01_vhod.html", "w", encoding="utf-8").write("""<!DOCTYPE html><html lang="ru"><head><meta charset="utf-8"><link rel="stylesheet" href="style.css"></head>
<body style="display:grid;place-items:center;min-height:100vh"><div class="panel" style="width:340px;padding:20px 22px">
<h1 style="margin-bottom:4px">Ай Хыс</h1><div class="muted" style="margin-bottom:16px">Учет комиссионной торговли</div>
<div class="form" style="grid-template-columns:70px 1fr"><label>Логин</label><input value="todysheva"><label>Пароль</label><input type="password" value="12345678"></div>
<div class="msg err" style="margin:12px 0 0">Неверный логин или пароль</div>
<div style="margin-top:14px;display:flex;justify-content:flex-end"><button class="primary">Войти</button></div></div></body></html>""")

# 2. Главное окно (Продажа + напоминания)
page("02_glavnoe", "sale", """
<div class="bar"><h1 class="grow" style="margin:0">Продажа № П-000127 от 21.12.2026</h1><span class="tag">не проведен</span></div>
<div class="grid2" style="grid-template-columns:1fr 300px">
<div>
<div class="bar"><input class="scan" placeholder="Штрихкод, инвентарный номер или название" value="000418"><button>Найти</button><span class="hint">F2 – поиск по названию</span></div>
<div class="msg err">Изделие 000391 «Серьги "Солнце"» нельзя продать: не указан УИН ГИИС ДМДК</div>
<table><tr><th class="n">№</th><th>Инв. номер</th><th>Изделие</th><th>Мастер</th><th class="n">Кол.</th><th class="n">Цена, ₽</th><th class="n">Вознагр., %</th><th class="n">Вознагр., ₽</th><th class="n">Мастеру, ₽</th></tr>
<tr><td class="n">1</td><td>000412</td><td>Войлочная сумка «Тайга»</td><td>Кызласова Е. П.</td><td class="n">1</td><td class="n">3 200,00</td><td class="n">25</td><td class="n">800,00</td><td class="n">2 400,00</td></tr>
<tr class="sel"><td class="n">2</td><td>000418</td><td>Подвеска «Ворон», серебро 925</td><td>Чертыков А. И.</td><td class="n">1</td><td class="n">4 750,00</td><td class="n">20</td><td class="n">950,00</td><td class="n">3 800,00</td></tr>
<tr><td class="n">3</td><td>000205</td><td>Магнит «Хурээ»</td><td>Боргоякова Н. С.</td><td class="n">2</td><td class="n">180,00</td><td class="n">30</td><td class="n">108,00</td><td class="n">252,00</td></tr>
</table>
<div class="panel" style="margin-top:12px;display:flex;justify-content:space-between;align-items:flex-end">
<div class="form" style="grid-template-columns:110px 180px"><label>Оплата</label><select><option>Банковская карта</option><option>Наличные</option></select></div>
<div class="totals"><span>Итого:</span><b>8 310,00 ₽</b><span class="muted">вознаграждение магазина:</span><b class="muted">1 858,00 ₽</b><span class="muted">мастерам:</span><b class="muted">6 452,00 ₽</b></div></div>
<div class="bar" style="justify-content:flex-end"><button>Удалить строку</button><button>Записать</button><button class="primary">Провести (F9)</button></div>
</div>
<div><div class="panel"><h2>Напоминания</h2><ul class="list" style="padding-left:18px;margin:0">
<li><span class="tag warn">УИН</span> 2 украшения из серебра без УИН</li>
<li><span class="tag warn">90 дней</span> 14 изделий в продаже дольше 90 дней</li>
<li><span class="tag">выплаты</span> 6 мастерам начислено к выплате 31 640,00 ₽</li></ul></div>
<div class="panel"><h2>Сегодня</h2><div class="kv" style="display:grid;grid-template-columns:1fr auto;gap:4px"><span class="muted">Продаж</span><b>9</b><span class="muted">Выручка</span><b>27 930,00 ₽</b><span class="muted">Принято изделий</span><b>12</b></div></div></div>
</div>""")

# 3. Прием на комиссию
page("03_priem", "intake", """
<div class="bar"><h1 class="grow" style="margin:0">Прием на комиссию № ПР-000058 от 21.12.2026</h1><span class="tag">не проведен</span></div>
<div class="panel form" style="grid-template-columns:120px 320px 120px 1fr"><label>Мастер</label><select><option>Чертыков Аркадий Иванович</option></select>
<label>Договор</label><select><option>№ 17 от 02.09.2026, 20 %</option></select></div>
<table><tr><th class="n">№</th><th>Наименование</th><th>Категория</th><th>Материал</th><th class="n">Кол.</th><th class="n">Цена мастера, ₽</th><th>Украшение</th></tr>
<tr><td class="n">1</td><td>Подвеска «Ворон»</td><td>Украшения</td><td>Серебро</td><td class="n">1</td><td class="n">4 750,00</td><td>подвеска, Ag 925, 6,8 г</td></tr>
<tr class="sel"><td class="n">2</td><td>Серьги «Солнце»</td><td>Украшения</td><td>Серебро</td><td class="n">1</td><td class="n">5 300,00</td><td>серьги, Ag 925, 7,2 г</td></tr>
<tr><td class="n">3</td><td>Нож с рукоятью из рога</td><td>Изделия из рога и кости</td><td>Рог марала</td><td class="n">1</td><td class="n">7 900,00</td><td class="muted">–</td></tr></table>
<div class="panel" style="margin-top:12px"><h2>Характеристики украшения (строка 2)</h2>
<div class="form" style="grid-template-columns:110px 200px 110px 200px">
<label>Вид</label><select><option>Серьги</option></select><label>Размер</label><input placeholder="–">
<label>Металл</label><select><option>Серебро</option></select><label>Проба</label><input value="925">
<label>Масса, г</label><input value="7,2"><label>УИН</label><input placeholder="16 цифр, можно позже"></div>
<h2 style="margin-top:12px">Вставки</h2><table style="width:520px"><tr><th>Вид вставки</th><th class="n">Кол.</th><th class="n">Масса, г</th></tr><tr><td>Бирюза</td><td class="n">2</td><td class="n">0,9</td></tr></table></div>
<div class="bar" style="justify-content:flex-end"><button>Добавить изделие</button><button>Записать</button><button class="primary">Провести и напечатать квитанцию</button></div>""")

# 4. Мастер
page("04_master", "masters", """
<h1>Мастер: Кызласова Елена Петровна</h1>
<div class="grid2"><div class="panel form"><label>Фамилия</label><input value="Кызласова"><label>Имя</label><input value="Елена"><label>Отчество</label><input value="Петровна">
<label>Телефон</label><input value="+7 913 000-12-34"><label>Статус</label><select><option>Самозанятый</option></select><label>ИНН</label><input value="190100000000">
<label>Способ выплаты</label><select><option>Перевод на карту</option></select><label>Примечание</label><textarea rows="2">Войлок, сумки и шапки</textarea></div>
<div><div class="panel"><h2>Договоры</h2><table><tr><th>Номер</th><th>Дата</th><th class="n">Вознагр., %</th><th>Действует</th></tr><tr><td>9</td><td>15.03.2026</td><td class="n">25</td><td><span class="tag ok">да</span></td></tr><tr><td>3</td><td>10.01.2026</td><td class="n">30</td><td>нет</td></tr></table></div>
<div class="panel"><h2>Расчеты</h2><div class="kv" style="display:grid;grid-template-columns:1fr auto;gap:4px"><span class="muted">Изделий в продаже</span><b>23</b><span class="muted">Продано за все время</span><b>61</b><span class="muted">Начислено к выплате</span><b>2 400,00 ₽</b></div>
<div class="bar" style="margin:10px 0 0;justify-content:flex-end"><button>Отчет комиссионера</button><button class="primary">Выплатить</button></div></div></div></div>
<div class="bar" style="justify-content:flex-end"><button>В архив</button><button class="primary">Сохранить</button></div>""", user="Администратор: Майнагашева О. Н.")

# 5. Задолженность и выплаты / отчет комиссионера
page("05_vyplaty", "payouts", """
<h1>Задолженность перед мастерами</h1>
<div class="bar"><label class="muted">Период</label><input value="01.12.2026" style="width:110px">–<input value="21.12.2026" style="width:110px"><button>Сформировать</button><span class="grow"></span><button>Печать</button><button>Экспорт в CSV</button></div>
<table><tr><th>Мастер</th><th class="n">Продано, шт.</th><th class="n">Выручка, ₽</th><th class="n">Вознаграждение, ₽</th><th class="n">Начислено, ₽</th><th class="n">Выплачено, ₽</th><th class="n">Долг, ₽</th></tr>
<tr><td>Боргоякова Н. С.</td><td class="n">14</td><td class="n">5 840,00</td><td class="n">1 752,00</td><td class="n">4 088,00</td><td class="n">3 500,00</td><td class="n"><b>588,00</b></td></tr>
<tr class="sel"><td>Кызласова Е. П.</td><td class="n">3</td><td class="n">9 600,00</td><td class="n">2 400,00</td><td class="n">7 200,00</td><td class="n">4 800,00</td><td class="n"><b>2 400,00</b></td></tr>
<tr><td>Чертыков А. И.</td><td class="n">2</td><td class="n">12 650,00</td><td class="n">2 530,00</td><td class="n">10 120,00</td><td class="n">0,00</td><td class="n"><b>10 120,00</b></td></tr>
<tr><th>Итого</th><th class="n">19</th><th class="n">28 090,00</th><th class="n">6 682,00</th><th class="n">21 408,00</th><th class="n">8 300,00</th><th class="n">13 108,00</th></tr></table>
<div class="panel" style="margin-top:12px;width:560px"><h2>Выплата мастеру Кызласовой Е. П.</h2>
<div class="form" style="grid-template-columns:120px 1fr"><label>Сумма, ₽</label><input value="3 000,00"><label>Способ</label><select><option>Перевод на карту</option></select></div>
<div class="msg err" style="margin:10px 0 0">Сумма выплаты 3 000,00 ₽ больше долга 2 400,00 ₽</div>
<div class="bar" style="margin:10px 0 0;justify-content:flex-end"><button class="primary">Провести выплату</button></div></div>""", user="Администратор: Майнагашева О. Н.")

# мобильные
mobile("06_m_poisk", """<button class="big primary">Сканировать штрихкод</button><input class="big" placeholder="Поиск по названию" value="ворон">
<div class="card"><div class="muted">000418 · Украшения</div><b>Подвеска «Ворон», серебро 925</b><div class="price">4 750 ₽</div>
<div class="kv"><span>Мастер</span><span>Чертыков А. И.</span><span>Состояние</span><span><span class="tag ok">в продаже</span></span><span>Металл</span><span>серебро 925, 6,8 г</span><span>УИН</span><span>есть</span><span>Принято</span><span>21.12.2026</span></div></div>""", "find")
mobile("07_m_prodazhi", """<h2>Продажи за 21.12.2026</h2><div class="card"><div class="kv"><span>Чеков</span><b>9</b><span>Выручка</span><b>27 930 ₽</b><span>Наличные</span><span>6 100 ₽</span><span>Карта</span><span>21 830 ₽</span></div></div>
<table><tr><th>Время</th><th>Изделие</th><th class="n">Сумма</th></tr><tr><td>16:42</td><td>Сумка «Тайга»</td><td class="n">3 200</td></tr><tr><td>16:42</td><td>Подвеска «Ворон»</td><td class="n">4 750</td></tr><tr><td>15:10</td><td>Магнит «Хурээ» ×2</td><td class="n">360</td></tr><tr><td>13:05</td><td>Шапка войлочная</td><td class="n">2 600</td></tr></table>""", "sales")
mobile("08_m_podkl", """<h2>Подключение к магазину</h2><div class="card"><div class="form" style="grid-template-columns:90px 1fr"><label>Адрес</label><input value="192.168.1.20:8765"><label>Код</label><input value="4826"></div>
<p class="hint">Адрес и код показаны в настольной программе: Сервис → Мобильное приложение.</p></div>
<div class="msg err">Не удалось подключиться: неверный код</div><button class="big primary">Подключиться</button>""", "find")
print("ok")
