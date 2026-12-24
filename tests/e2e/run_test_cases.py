"""Прогон тест-кейсов ТК-01 – ТК-26 через интерфейс настольного и мобильного приложений.

Запуск (из корня репозитория):
    cargo build -p aikhys-server --bin aikhys-devweb
    python3 tests/e2e/run_test_cases.py
Нужны: Python 3, playwright, браузер Chrome/Chromium, zbarimg (для проверки штрихкода ценника).
Результаты пишутся в docs/tests/test_cases_result.json, снимки экрана – в docs/tests/shots.
"""
import asyncio, json, os, re, shutil, subprocess, sys, tempfile, time, urllib.request
from playwright.async_api import async_playwright

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SHOTS = os.path.join(ROOT, "docs", "tests", "shots")
CHROME = os.environ.get("CHROME", shutil.which("google-chrome") or shutil.which("chromium") or "")
RESULTS = []


def record(tc, actual, passed):
    RESULTS.append({"id": tc, "actual": actual, "passed": bool(passed)})
    print(("ПРОЙДЕН " if passed else "НЕ ПРОЙДЕН ") + tc + ": " + actual)


def http(method, path, key):
    req = urllib.request.Request("http://127.0.0.1:8765" + path, method=method, headers={"x-key": key} if key else {})
    try:
        with urllib.request.urlopen(req) as r:
            return r.status, json.loads(r.read() or b"null")
    except urllib.error.HTTPError as e:
        body = e.read()
        return e.code, (json.loads(body) if body else None)


async def login(pg, user, password="demo1234"):
    if await pg.query_selector("#logout"):
        await pg.click("#logout")
        await pg.wait_for_selector("#l-login")
    await pg.fill("#l-login", user)
    await pg.fill("#l-pass", password)
    await pg.click("text=Войти")
    await pg.wait_for_timeout(500)


async def open_page(pg, name):
    await pg.click(f".side a[data-page={name}]")
    await pg.wait_for_timeout(400)


async def flash(pg):
    el = await pg.query_selector("#modal #flash:not([hidden])") or await pg.query_selector("#flash:not([hidden])")
    return (await el.inner_text()).strip() if el else ""


async def scan(pg, code):
    await pg.fill("#scan", code)
    await pg.press("#scan", "Enter")
    await pg.wait_for_timeout(350)


async def sale_error(pg):
    el = await pg.query_selector("#page .msg.err")
    return (await el.inner_text()).strip() if el else ""


async def main():
    os.makedirs(SHOTS, exist_ok=True)
    tmp = tempfile.mkdtemp()
    db = os.path.join(tmp, "test.db")
    server = subprocess.Popen([os.path.join(ROOT, "target", "debug", "aikhys-devweb"), db, os.path.join(ROOT, "apps", "desktop", "ui"), "--demo"],
                              stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    mobile_ui = subprocess.Popen([sys.executable, "-m", "http.server", "8081", "-d", os.path.join(ROOT, "apps", "mobile", "ui")],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(3)
    try:
        async with async_playwright() as p:
            b = await p.chromium.launch(executable_path=CHROME, args=["--no-sandbox", "--lang=ru-RU"], env={**os.environ, "LANG": "ru_RU.UTF-8", "LC_ALL": "ru_RU.UTF-8"})
            pg = await b.new_page(viewport={"width": 1280, "height": 760}, device_scale_factor=2)
            page_errors = []
            pg.on("pageerror", lambda e: page_errors.append(str(e)))
            pg.on("dialog", lambda d: asyncio.ensure_future(d.accept()))
            await pg.goto("http://127.0.0.1:8080/")
            await pg.wait_for_selector("#l-login")
            await pg.evaluate("window.print = () => { window.__printed = (window.__printed || 0) + 1 }")

            # ТК-01 неверный пароль
            await login(pg, "seller", "wrongpass1")
            msg = await flash(pg)
            await pg.screenshot(path=f"{SHOTS}/tk01.png")
            record("ТК-01", f"Вход не выполнен, сообщение «{msg}»", msg == "Неверный логин или пароль" and not await pg.query_selector("#logout"))

            # ТК-02 блокировка после пяти неверных попыток
            for _ in range(4):
                await login(pg, "seller", "wrongpass1")
            await login(pg, "seller", "demo1234")
            msg = await flash(pg)
            record("ТК-02", f"Верный пароль после пяти ошибок отклонен: «{msg}»", "заблокирован" in msg and not await pg.query_selector("#logout"))
            await pg.wait_for_timeout(31_000)

            # ТК-03 вход продавца, служебные разделы скрыты
            await login(pg, "seller")
            menu = await pg.inner_text(".side")
            hidden = "Пользователи" not in menu and "Резервная копия" not in menu
            await pg.screenshot(path=f"{SHOTS}/tk03.png")
            record("ТК-03", "Вход выполнен, разделов «Пользователи» и «Резервная копия» в меню нет" if hidden else "Служебные разделы видны продавцу", hidden)

            # ТК-08 продажа нескольких изделий, расчет вознаграждения
            for code in ["3", "7", "7"]:
                await scan(pg, code)
            totals = await pg.inner_text(".totals")
            nums = [n.strip() for n in re.findall(r"\d[\d\s]*,\d\d", totals)]
            await pg.screenshot(path=f"{SHOTS}/tk08.png")
            await pg.keyboard.press("F9")
            await pg.wait_for_timeout(700)
            posted = await flash(pg)
            record("ТК-08", f"Итого {nums[0]}, вознаграждение {nums[1]}, мастерам {nums[2]}; «{posted}»",
                   nums == ["2 260,00", "583,00", "1 677,00"] and "проведена" in posted)

            # ТК-09 продажа украшения из драгметалла без УИН
            await scan(pg, "5")
            err = await sale_error(pg)
            await pg.screenshot(path=f"{SHOTS}/tk09.png")
            record("ТК-09", f"Строка не добавлена: «{err}»", "Не указан УИН" in err and not await pg.query_selector("[data-del]"))

            # ТК-04 новый мастер, проверка ИНН (администратор)
            await login(pg, "admin")
            await open_page(pg, "masters")
            await pg.click("#m-new")
            await pg.wait_for_timeout(300)
            for sel, v in [("#m-last", "Сагалакова"), ("#m-first", "Анна"), ("#m-mid", "Ивановна"), ("#m-phone", "+7 900 111-22-33"), ("#m-inn", "19010000000")]:
                await pg.fill(sel, v)
            await pg.click("#m-save")
            await pg.wait_for_timeout(400)
            e1 = await flash(pg)
            await pg.fill("#m-inn", "190100000001")
            await pg.click("#m-save")
            await pg.wait_for_timeout(600)
            title = await pg.inner_text("h1")
            record("ТК-04", f"ИНН из 11 цифр: «{e1}»; ИНН из 12 цифр: «{title}» сохранен", "12 цифр" in e1 and "Сагалакова" in title)

            # ТК-05 договор комиссии
            await pg.click("#c-new")
            await pg.fill("#c-num", "30")
            await pg.fill("#c-pct", "100,01")
            await pg.click("#c-ok")
            await pg.wait_for_timeout(400)
            e2 = await flash(pg)
            await pg.fill("#c-pct", "25")
            await pg.click("#c-ok")
            await pg.wait_for_timeout(600)
            contracts = await pg.inner_text(".panel table.mini")
            record("ТК-05", f"100,01 %: «{e2}»; 25 %: договор № 30 сохранен и действует", "от 0 до 100" in e2 and "30" in contracts and "да" in contracts)

            # ТК-07 прием с нулевой ценой и ТК-06 прием украшения без УИН
            await open_page(pg, "intake")
            await pg.select_option("#i-master", label="Сагалакова Анна Ивановна")
            await pg.wait_for_timeout(500)
            r = 'tr[data-row="0"] '
            await pg.fill(r + "[data-f=name]", "Серьги «Тамга»")
            await pg.dispatch_event(r + "[data-f=name]", "change")
            await pg.select_option(r + "[data-f=category_id]", label="Украшения")
            await pg.select_option(r + "[data-f=material_id]", label="Серебро")
            await pg.fill(r + "[data-f=price]", "0")
            await pg.dispatch_event(r + "[data-f=price]", "change")
            await pg.check(r + "[data-f=jew]")
            await pg.wait_for_timeout(400)
            await pg.check("[data-j=has_p]")
            await pg.wait_for_timeout(400)
            await pg.fill("[data-p=weight]", "5,2")
            await pg.dispatch_event("[data-p=weight]", "change")
            await pg.click("#i-post")
            await pg.wait_for_timeout(500)
            e3 = await flash(pg)
            record("ТК-07", f"Документ не проведен: «{e3}»", e3 == "Строка 1: Цена должна быть больше нуля")
            await pg.fill(r + "[data-f=price]", "4 200")
            await pg.dispatch_event(r + "[data-f=price]", "change")
            await pg.screenshot(path=f"{SHOTS}/tk06_form.png")
            before = await pg.evaluate("window.__printed || 0")
            await pg.click("#i-post")
            await pg.wait_for_timeout(800)
            done = await flash(pg)
            printed = await pg.evaluate("window.__printed || 0") - before
            receipt = await pg.inner_text("#print")
            await open_page(pg, "sale")
            rem = await pg.inner_text(".list")
            uin_line = next((x for x in rem.splitlines() if "без УИН" in x), "")
            record("ТК-06", f"«{done}»; на печать отправлены квитанция и ценник; напоминание «{uin_line.strip()}»",
                   "проведен" in done and printed == 1 and "Квитанция" in receipt and "2 укр." in uin_line)

            # ТК-19 штрихкод на ценнике читается сканером
            tag_html = await pg.evaluate("tagsHtml([{name: 'Серьги «Тамга»', price: '4 200,00', inventory_no: '000010'}])")
            tp = await b.new_page(viewport={"width": 420, "height": 320}, device_scale_factor=3)
            await tp.set_content(f"<link rel=stylesheet href='http://127.0.0.1:8080/style.css'><div style='background:#fff;padding:24px'>{tag_html}</div>")
            await tp.wait_for_timeout(300)
            await tp.screenshot(path=f"{SHOTS}/tk19_tag.png")
            await tp.close()
            z = subprocess.run(["zbarimg", "-q", f"{SHOTS}/tk19_tag.png"], capture_output=True, text=True).stdout.strip()
            record("ТК-19", f"Сканер прочитал штрихкод ценника: «{z}»", z == "CODE-128:000010")

            # ТК-10 УИН и ТК-11 изменение цены
            await open_page(pg, "items")
            await pg.fill("#f-q", "000005")
            await pg.click("#f-go")
            await pg.wait_for_timeout(500)
            await pg.click("#page tr.click >> nth=0")
            await pg.wait_for_timeout(500)
            await pg.click("#c-uin")
            await pg.fill("#a-uin", "4719 001")
            await pg.click("#a-ok")
            await pg.wait_for_timeout(400)
            e4 = await flash(pg)
            await pg.fill("#a-uin", "4719001000456")
            await pg.click("#a-ok")
            await pg.wait_for_timeout(600)
            await pg.click("#c-price")
            await pg.fill("#a-price", "5 600")
            await pg.click("#a-ok")
            await pg.wait_for_timeout(600)
            card = await pg.inner_text("#modal")
            await pg.screenshot(path=f"{SHOTS}/tk11.png")
            await pg.keyboard.press("Escape")
            record("ТК-11", "В карточке история цены: 5 300,00 → 5 600,00, основание «Заявление мастера от …»",
                   "5 300,00" in card and "5 600,00" in card and "Заявление мастера" in card)
            await open_page(pg, "sale")
            await scan(pg, "5")
            line_ok = await pg.query_selector("[data-del]") is not None
            await pg.keyboard.press("F9")
            await pg.wait_for_timeout(700)
            sold = await flash(pg)
            record("ТК-10", f"УИН с пробелом: «{e4}»; после ввода УИН серьги проданы: «{sold}»",
                   e4 == "УИН содержит недопустимые символы" and line_ok and "5 600,00" in sold)

            debt_js = "(n) => { const tr = [...document.querySelectorAll('#page tbody tr')].find(t => t.innerText.includes(n)); return tr ? tr.cells[6].innerText.trim() : '' }"

            # ТК-12 возврат от покупателя
            await open_page(pg, "debts")
            b1 = await pg.evaluate(debt_js, "Боргоякова")
            await open_page(pg, "journal")
            await pg.select_option("#j-kind", "sale")
            await pg.fill("#j-from", "2026-12-01")
            await pg.click("#j-go")
            await pg.wait_for_timeout(500)
            await pg.dblclick("#page tr.click:has-text('П-000002')")
            await pg.wait_for_timeout(500)
            inp = "#modal [data-line] >> nth=0"
            await pg.fill(inp, "7")
            await pg.fill("#r-reason", "Брак")
            await pg.click("#r-ok")
            await pg.wait_for_timeout(400)
            e5 = await flash(pg)
            await pg.fill(inp, "1")
            await pg.click("#r-ok")
            await pg.wait_for_timeout(600)
            ret = await flash(pg)
            await open_page(pg, "debts")
            b2 = await pg.evaluate(debt_js, "Боргоякова")
            record("ТК-12", f"7 шт.: «{e5}»; 1 шт.: «{ret}»; долг перед Боргояковой {b1} → {b2}",
                   e5 == "Возвращается больше, чем продано" and "проведен" in ret and (b1, b2) == ("960,00", "834,00"))

            # ТК-14 выплата мастеру
            await pg.click("[data-pay][data-name*='Боргоякова']")
            await pg.wait_for_timeout(300)
            await pg.fill("#p-sum", "835")
            await pg.click("#p-ok")
            await pg.wait_for_timeout(400)
            e6 = await flash(pg)
            await pg.screenshot(path=f"{SHOTS}/tk14.png")
            await pg.fill("#p-sum", "834")
            await pg.click("#p-ok")
            await pg.wait_for_timeout(700)
            paid = await flash(pg)
            b3 = await pg.evaluate(debt_js, "Боргоякова")
            record("ТК-14", f"835,00: «{e6}»; 834,00: «{paid}», долг {b3}", e6 == "Сумма больше долга 834,00 руб." and "проведена" in paid and b3 == "0,00")

            # ТК-13 возврат изделия мастеру
            await open_page(pg, "items")
            await pg.fill("#f-q", "000006")
            await pg.click("#f-go")
            await pg.wait_for_timeout(500)
            await pg.click("#page tr.click >> nth=0")
            await pg.wait_for_timeout(500)
            before = await pg.evaluate("window.__printed || 0")
            await pg.click("#c-ret")
            await pg.click("#a-ok")
            await pg.wait_for_timeout(700)
            card = await pg.inner_text("#modal")
            act = await pg.inner_text("#print")
            await pg.keyboard.press("Escape")
            record("ТК-13", "Состояние ножа «Возвращено мастеру», акт возврата отправлен на печать",
                   "Возвращено мастеру" in card and "Акт возврата" in act and await pg.evaluate("window.__printed || 0") > before)

            # ТК-15 отчет комиссионера
            await open_page(pg, "masters")
            await pg.fill("#m-q", "кызл")
            await pg.click("#m-go")
            await pg.wait_for_timeout(500)
            await pg.click("#page tr.click >> nth=0")
            await pg.wait_for_timeout(500)
            await pg.click("#m-rep")
            await pg.fill("#r-from", "2026-12-01")
            await pg.click("#r-ok")
            await pg.wait_for_timeout(700)
            rep = await pg.inner_text("#print")
            m = re.search(r"Выручка: ([\d ,]+) руб.*?комиссионера: ([\d ,]+) руб.*?конец периода: ([\d ,]+) руб", rep, re.S)
            vals = [x.strip() for x in m.groups()] if m else []
            record("ТК-15", f"Выручка {vals[0]}, вознаграждение {vals[1]}, задолженность на конец {vals[2]}" if vals else "Отчет не сформирован",
                   vals == ["7 700,00", "1 925,00", "5 775,00"])

            # ТК-16 отмена проведения продажи
            await open_page(pg, "journal")
            await pg.select_option("#j-kind", "sale")
            await pg.fill("#j-from", "2026-12-01")
            await pg.click("#j-go")
            await pg.wait_for_timeout(500)
            await pg.click("#page tr.click:has-text('П-000006') [data-unpost]")
            await pg.wait_for_timeout(700)
            unp = await flash(pg)
            await pg.screenshot(path=f"{SHOTS}/tk16.png")
            await open_page(pg, "items")
            await pg.fill("#f-q", "000005")
            await pg.select_option("#f-st", "")
            await pg.click("#f-go")
            await pg.wait_for_timeout(500)
            st = await pg.inner_text("#page tbody")
            record("ТК-16", f"Продажа П-000006: «{unp}»; серьги снова в состоянии «В продаже»",
                   unp == "Проведение отменено" and "В продаже" in st)

            # ТК-17 резервная копия
            await open_page(pg, "backup")
            await pg.fill("#b-dir", tmp)
            await pg.click("#b-go")
            await pg.wait_for_timeout(800)
            bk = await flash(pg)
            path = bk.split(": ", 1)[-1]
            import sqlite3
            ok = os.path.exists(path)
            n_copy = sqlite3.connect(path).execute("select count(*) from item").fetchone()[0] if ok else -1
            n_live = sqlite3.connect(db).execute("select count(*) from item").fetchone()[0]
            record("ТК-17", f"Создан файл {os.path.basename(path)}, изделий в копии {n_copy}, в рабочей базе {n_live}", ok and n_copy == n_live)

            # ТК-18 мобильное приложение
            mob = await b.new_page(viewport={"width": 375, "height": 720}, device_scale_factor=2)
            mob.on("pageerror", lambda e: page_errors.append(str(e)))
            await mob.goto("http://127.0.0.1:8081/")
            await mob.fill("#addr", "127.0.0.1")
            await mob.fill("#code", "1111")
            await mob.click("#go")
            await mob.wait_for_timeout(600)
            mm = await mob.inner_text(".msg")
            await mob.fill("#code", "4826")
            await mob.click("#go")
            await mob.wait_for_timeout(600)
            await mob.fill("#q", "ворон")
            await mob.press("#q", "Enter")
            await mob.wait_for_timeout(600)
            card = await mob.inner_text("#res")
            await mob.screenshot(path=f"{SHOTS}/tk18.png")
            s405, _ = http("POST", "/api/ping", "4826")
            s401, _ = http("GET", "/api/ping", "")
            record("ТК-18", f"Неверный код: «{mm}»; верный код: найдена «Подвеска «Ворон»»; запрос без кода {s401}, POST {s405}",
                   "Неверный код" in mm and "Ворон" in card and s405 == 405 and s401 == 401)
            # ТК-20 справочник категорий
            await open_page(pg, "refs")
            for _ in range(2):
                await pg.click("#r-add")
                await pg.select_option("#r-t", "category")
                await pg.fill("#r-n", "Сумки")
                await pg.click("#r-ok")
                await pg.wait_for_timeout(500)
            e7 = await flash(pg)
            await pg.keyboard.press("Escape")
            cats = await pg.inner_text("#page .panel >> nth=0")
            record("ТК-20", f"Категория «Сумки» добавлена; повторное добавление: «{e7}»", "Сумки" in cats and e7 == "Такая запись уже есть")

            # ТК-21 продажи за день и остатки на телефоне
            await open_page(pg, "reports")
            rep = await pg.inner_text("#page")
            checks_pc = re.search(r"Чеков: (\d+)", rep).group(1)
            await mob.click("nav a[data-tab=sales]")
            await mob.wait_for_timeout(600)
            sales = await mob.inner_text("#main")
            await mob.screenshot(path=f"{SHOTS}/tk21_sales.png")
            checks_m = re.search(r"Чеков\s+(\d+)", sales).group(1)
            await mob.click("nav a[data-tab=stock]")
            await mob.wait_for_timeout(600)
            stock = await mob.inner_text("#main")
            record("ТК-21", f"Чеков за день на телефоне {checks_m}, в настольной программе {checks_pc}; остатки по категориям показаны",
                   checks_m == checks_pc and "Украшения" in stock)
            # ТК-26 отчеты: остатки по мастерам и продажи за период
            await open_page(pg, "journal")
            await pg.select_option("#j-kind", "sale")
            await pg.fill("#j-from", "2026-12-01")
            await pg.click("#j-go")
            await pg.wait_for_timeout(500)
            posted_sales = await pg.evaluate("[...document.querySelectorAll('#page tr.click')].filter(t => t.dataset.posted === '1').length")
            await open_page(pg, "reports")
            await pg.fill("#s-from", "2026-12-01")
            await pg.click("#s-go")
            await pg.wait_for_timeout(600)
            rep = await pg.inner_text("#sales-panel")
            checks_period = int(re.search(r"Чеков: (\d+)", rep).group(1))
            pieces = await pg.evaluate("""() => [...document.querySelectorAll('#page .panel')].slice(0, 2)
                .map(p => [...p.querySelectorAll('tr')].slice(1).reduce((a, tr) => a + +tr.cells[2].innerText, 0))""")
            await pg.screenshot(path=f"{SHOTS}/tk26.png")
            record("ТК-26", f"Продажи с 01.12.2026: чеков {checks_period}, проведенных продаж в журнале {posted_sales}; "
                   f"штук в остатках по категориям {pieces[0]}, по мастерам {pieces[1]}",
                   checks_period == posted_sales and pieces[0] == pieces[1] and pieces[0] > 0)

            # ТК-22 вопрос «Сохранить изменения?» и запись продажи без проведения
            await open_page(pg, "sale")
            await scan(pg, "8")
            await pg.click(".side a[data-page=items]")
            await pg.wait_for_timeout(400)
            q = await pg.inner_text("#modal")
            await pg.click("#q-cancel")
            await pg.wait_for_timeout(300)
            stayed = S_ok = (await pg.inner_text("h1")) == "Продажа" and await pg.query_selector("[data-del]") is not None
            await pg.click(".side a[data-page=items]")
            await pg.wait_for_timeout(300)
            await pg.screenshot(path=f"{SHOTS}/tk22.png")
            await pg.click("#q-yes")
            await pg.wait_for_timeout(700)
            saved = await flash(pg)
            await pg.fill("#f-q", "000008")
            await pg.click("#f-go")
            await pg.wait_for_timeout(400)
            st8 = await pg.inner_text("#page tbody")
            record("ТК-22", f"Вопрос «Сохранить изменения?»; «Отмена» – строка осталась в форме; «Да»: «{saved}»; браслет по-прежнему в продаже",
                   "Сохранить изменения?" in q and stayed and saved == "Продажа П-000007 записана без проведения" and "В продаже" in st8)

            # ТК-23 журнал с отбором по мастеру, открытие черновика и проведение под тем же номером
            await open_page(pg, "journal")
            await pg.select_option("#j-kind", "")
            await pg.fill("#j-from", "2026-12-01")
            await pg.select_option("#j-master", "3")
            await pg.click("#j-go")
            await pg.wait_for_timeout(500)
            jt = await pg.inner_text("#page tbody")
            await pg.screenshot(path=f"{SHOTS}/tk23.png")
            only_borg = "П-000007" in jt and "П-000002" in jt and "П-000004" not in jt and "Кызласова" not in jt and "Чертыков" not in jt
            await pg.dblclick("#page tr.click:has-text('П-000007')")
            await pg.wait_for_timeout(700)
            tag = await pg.inner_text("#page .tag")
            await pg.keyboard.press("F9")
            await pg.wait_for_timeout(700)
            posted7 = await flash(pg)
            record("ТК-23", f"В журнале только документы Боргояковой; черновик открыт в форме («{tag}»); F9: «{posted7}»",
                   only_borg and tag == "черновик П-000007" and posted7.startswith("Продажа П-000007 проведена"))

            # ТК-24 повторное проведение и удаление непроведенного документа
            await open_page(pg, "journal")
            await pg.select_option("#j-master", "")
            await pg.select_option("#j-kind", "sale")
            await pg.click("#j-go")
            await pg.wait_for_timeout(500)
            await pg.click("#page tr.click:has-text('П-000007') [data-unpost]")
            await pg.wait_for_timeout(600)
            await pg.click("#page tr.click:has-text('П-000007') [data-repost]")
            await pg.wait_for_timeout(600)
            rp = await flash(pg)
            await pg.click("#page tr.click:has-text('П-000007') [data-unpost]")
            await pg.wait_for_timeout(600)
            await pg.click("#page tr.click:has-text('П-000007') [data-delete]")
            await pg.wait_for_timeout(600)
            dl = await flash(pg)
            gone = "П-000007" not in await pg.inner_text("#page tbody")
            record("ТК-24", f"«Провести»: «{rp}»; после повторной отмены «Удалить»: «{dl}», документа в журнале нет",
                   rp == "Документ проведен" and dl == "Документ удален" and gone)

            # ТК-25 восстановление из резервной копии ТК-17
            await open_page(pg, "backup")
            await pg.fill("#b-file", path)
            await pg.click("#b-restore")
            await pg.wait_for_timeout(1000)
            rs = await flash(pg)
            on_login = await pg.query_selector("#l-login") is not None
            await login(pg, "admin")
            await open_page(pg, "journal")
            await pg.select_option("#j-kind", "")
            await pg.click("#j-go")
            await pg.wait_for_timeout(500)
            jt2 = await pg.inner_text("#page tbody")
            n_live2 = sqlite3.connect(db).execute("select count(*) from item").fetchone()[0]
            record("ТК-25", f"«{rs.split('.')[0]}», нужен повторный вход; изделий в базе {n_live2}, документов ТК-22 – ТК-24 нет",
                   rs.startswith("База восстановлена") and on_login and n_live2 == n_copy and "П-000007" not in jt2)
            record("ТК-JS", f"Ошибок JavaScript в интерфейсе: {len(page_errors)}" + ("; " + " | ".join(page_errors) if page_errors else ""), not page_errors)
            await b.close()
    finally:
        server.terminate()
        mobile_ui.terminate()
    out = os.path.join(ROOT, "docs", "tests", "test_cases_result.json")
    json.dump(RESULTS, open(out, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print(f"Пройдено {sum(r['passed'] for r in RESULTS)} из {len(RESULTS)}")


asyncio.run(main())
