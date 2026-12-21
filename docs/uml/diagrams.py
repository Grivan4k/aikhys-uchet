import sys
from uml import D

OUT = sys.argv[1] if len(sys.argv) > 1 else "."


def save(d, name, title):
    d.png("%s/%s.png" % (OUT, name)); d.drawio("%s/%s.drawio" % (OUT, name), title)


# ================= Прецеденты =================
u = D(1720, 1110)
u.frame(300, 30, 1100, 990, "АИС учета комиссионной торговли «Ай Хыс»")
seller = u.actor(150, 430, "Продавец")
admin = u.actor(1570, 560, "Администратор")
C1, C2, C3 = 520, 865, 1200
s_uc = [("Войти в систему", 110), ("Принять изделия\nна комиссию", 205), ("Изменить цену\nпо заявлению мастера", 300),
        ("Оформить продажу", 395), ("Оформить возврат\nот покупателя", 490), ("Оформить возврат\nмастеру", 585),
        ("Просмотреть отчеты", 680), ("Найти изделие\nс телефона", 775), ("Просмотреть продажи\nи остатки с телефона", 870)]
S = {}
for t, y in s_uc:
    S[t] = u.usecase(C1, y, t, 280, 70)
    u.line((175, 410), (C1 - 140, y))
a_uc = [("Вести мастеров\nи договоры", 170), ("Провести выплату\nмастеру", 290), ("Сформировать отчет\nкомиссионера", 410),
        ("Списать изделие", 530), ("Управлять\nпользователями", 650), ("Создать резервную\nкопию базы", 770)]
A = {}
for t, y in a_uc:
    A[t] = u.usecase(C3, y, t, 280, 70)
    u.line((1545, 540), (C3 + 140, y))
inc = {}
for t, y in [("Напечатать квитанцию\nи ценники", 130), ("Указать характеристики\nукрашения", 230),
             ("Рассчитать задолженность\nперед мастером", 350), ("Найти изделие\nпо штрихкоду", 455), ("Проверить возможность\nпродажи", 560)]:
    inc[t] = u.usecase(C2, y, t, 290, 70)
u.arrow((C1 + 140, 200), (C2 - 145, 140), head="open", dash=True, label="«include»", lx=690, ly=140, size=16)
u.arrow((C2 - 145, 238), (C1 + 140, 212), head="open", dash=True, label="«extend»", lx=690, ly=232, size=16)
u.arrow((C1 + 140, 400), (C2 - 145, 455), head="open", dash=True, label="«include»", lx=672, ly=402, size=16)
u.arrow((C1 + 130, 410), (C2 - 140, 555), head="open", dash=True, label="«include»", lx=672, ly=500, size=16)
u.arrow((C3 - 140, 290), (C2 + 145, 350), head="open", dash=True, label="«include»", lx=1040, ly=290, size=16)
u.arrow((C3 - 140, 410), (C2 + 145, 360), head="open", dash=True, label="«include»", lx=1040, ly=398, size=16)
# обобщение: Администратор – Продавец
u.arrow((1570, 640), (1570, 1060), (150, 1060), (150, 515), head="hollow")
save(u, "UC_precedenty", "Прецеденты")

# ================= Деятельность: продажа =================
a = D(1180, 1260)
cx = 470
st = a.start(cx, 40)
a1 = a.action(cx, 120, "Создать документ продажи", 320, 56)
a2 = a.action(cx, 220, "Отсканировать штрихкод\nили найти изделие по названию", 340, 64)
d1 = a.decision(cx, 330); a.label(cx - 44, 286, "Изделие найдено?", align="right", size=17)
d2 = a.decision(cx, 450); a.label(cx - 44, 406, "В продаже, остаток > 0?", align="right", size=17)
d3 = a.decision(cx, 570); a.label(cx - 44, 526, "Драгметалл без УИН?", align="right", size=17)
err = a.action(880, 450, "Показать причину отказа", 300, 56)
a3 = a.action(cx, 680, "Добавить строку: цена мастера,\nпроцент вознаграждения", 340, 64)
d4 = a.decision(cx, 790); a.label(cx + 44, 750, "Есть еще изделия?", size=17)
a4 = a.action(cx, 900, "Выбрать способ оплаты", 320, 56)
a5 = a.action(cx, 1000, "Провести документ\nв одной транзакции", 320, 64)
d5 = a.decision(cx, 1100); a.label(cx - 44, 1056, "Проведение успешно?", align="right", size=17)
err2 = a.action(880, 1100, "Отменить транзакцию,\nпоказать ошибку", 300, 64)
en = a.end(cx, 1200)
a.arrow((cx, 54), (cx, a1["t"]))
a.arrow((cx, a1["b"]), (cx, a2["t"]))
a.arrow((cx, a2["b"]), (cx, d1["t"]))
a.arrow((cx, d1["b"]), (cx, d2["t"]), label="[да]", lx=cx - 10, ly=370, align="right")
a.arrow((cx, d2["b"]), (cx, d3["t"]), label="[да]", lx=cx - 10, ly=490, align="right")
a.arrow((cx, d3["b"]), (cx, a3["t"]), label="[нет]", lx=cx - 10, ly=610, align="right")
a.arrow((d1["r"], 330), (880, 330), (880, err["t"]), label="[нет]", lx=d1["r"] + 10, ly=306)
a.arrow((d2["r"], 450), (err["l"], 450), label="[нет]", lx=d2["r"] + 160, ly=426)
a.arrow((d3["r"], 570), (880, 570), (880, err["b"]), label="[да]", lx=d3["r"] + 10, ly=546)
a.arrow((err["r"], 450), (1080, 450), (1080, 220), (a2["r"], 220))
a.arrow((cx, a3["b"]), (cx, d4["t"]))
a.arrow((d4["l"], 790), (170, 790), (170, 220), (a2["l"], 220), label="[да]", lx=d4["l"] - 10, ly=766, align="right")
a.arrow((cx, d4["b"]), (cx, a4["t"]), label="[нет]", lx=cx - 10, ly=830, align="right")
a.arrow((cx, a4["b"]), (cx, a5["t"]))
a.arrow((cx, a5["b"]), (cx, d5["t"]))
a.arrow((cx, d5["b"]), (cx, en["t"]), label="[да]", lx=cx - 10, ly=1140, align="right")
a.arrow((d5["r"], 1100), (err2["l"], 1100), label="[нет]", lx=d5["r"] + 10, ly=1076)
a.arrow((880, err2["b"]), (880, 1200), (cx + 16, 1200))
save(a, "ACT_prodazha", "Деятельность: продажа")

# ================= Деятельность: прием =================
b = D(1140, 1280)
cx = 450
b.start(cx, 40)
b1 = b.action(cx, 120, "Выбрать мастера", 300, 56)
bd1 = b.decision(cx, 225); b.label(cx - 44, 185, "Есть действующий\nдоговор?", align="right", size=17)
r1 = b.action(820, 225, "Оформить договор\nкомиссии", 280, 64)
b2 = b.action(cx, 360, "Добавить изделие: наименование,\nкатегория, материал, цена", 360, 64)
bd2 = b.decision(cx, 470); b.label(cx - 44, 430, "Украшение?", align="right", size=17)
r2 = b.action(820, 470, "Указать вид, размер\nи вставки", 280, 64)
bd3 = b.decision(820, 590); b.label(820 + 44, 550, "Драгоценный\nметалл?", size=17)
r3 = b.action(820, 700, "Указать металл, пробу,\nмассу и УИН", 280, 64)
m = b.decision(cx, 800, 24)
bd4 = b.decision(cx, 900); b.label(cx + 44, 860, "Есть еще изделия?", size=17)
b3 = b.action(cx, 1010, "Провести документ,\nприсвоить инвентарные номера", 360, 64)
b4 = b.action(cx, 1120, "Напечатать квитанцию\nи ценники", 320, 64)
b.end(cx, 1220)
b.arrow((cx, 54), (cx, b1["t"]))
b.arrow((cx, b1["b"]), (cx, bd1["t"]))
b.arrow((bd1["r"], 225), (r1["l"], 225), label="[нет]", lx=bd1["r"] + 10, ly=200)
b.arrow((cx, bd1["b"]), (cx, b2["t"]), label="[да]", lx=cx - 10, ly=270, align="right")
b.arrow((820, r1["b"]), (820, 360), (b2["r"], 360))
b.arrow((cx, b2["b"]), (cx, bd2["t"]))
b.arrow((bd2["r"], 470), (r2["l"], 470), label="[да]", lx=bd2["r"] + 10, ly=446)
b.arrow((820, r2["b"]), (820, bd3["t"]))
b.arrow((820, bd3["b"]), (820, r3["t"]), label="[да]", lx=810, ly=630, align="right")
b.arrow((bd3["l"], 590), (640, 590), (640, 800), (m["r"], 800), label="[нет]", lx=bd3["l"] - 10, ly=566, align="right")
b.arrow((820, r3["b"]), (820, 800), (m["r"] + 2, 800))
b.arrow((cx, bd2["b"]), (cx, m["t"]), label="[нет]", lx=cx - 10, ly=510, align="right")
b.arrow((cx, m["b"]), (cx, bd4["t"]))
b.arrow((bd4["l"], 900), (190, 900), (190, 360), (b2["l"], 360), label="[да]", lx=bd4["l"] - 10, ly=876, align="right")
b.arrow((cx, bd4["b"]), (cx, b3["t"]), label="[нет]", lx=cx - 10, ly=940, align="right")
b.arrow((cx, b3["b"]), (cx, b4["t"]))
b.arrow((cx, b4["b"]), (cx, 1204))
save(b, "ACT_priem", "Деятельность: прием")


# ================= Последовательность =================
def seq(name, title, parts, msgs, h, frames=()):
    w = 220 + 290 * (len(parts) - 1) + 220
    d = D(w, h)
    xs = {}
    for i, (k, text, kind) in enumerate(parts):
        x = 150 + 290 * i
        xs[k] = x
        if kind == "actor":
            d.actor(x, 95, text)
        else:
            d.box(x, 70, text, 240, 64)
        d.line((x, 175 if kind == "actor" else 102), (x, h - 30), dash=True)
    for f in frames:
        d.frame(f[0], f[1], f[2], f[3], "", tag=f[5])
        d.label(f[0] + 80, f[1] + 5, f[4], size=17, bg=True)
        for sep_y, sep_text in f[6]:
            d.line((f[0], sep_y), (f[0] + f[2], sep_y), dash=True)
            d.label(f[0] + 10, sep_y + 4, sep_text, size=17, bg=True)
    for y, a_, b_, text, kind in msgs:
        xa, xb = xs[a_], xs[b_]
        if a_ == b_:
            d.arrow((xa, y), (xa + 60, y), (xa + 60, y + 30), (xa + 2, y + 30), head="open")
            d.label(xa + 68, y - 2, text, size=16, bg=True)
            continue
        ret = kind == "ret"
        d.arrow((xa, y), (xb, y), head="open" if ret else "filled", dash=ret)
        lx = (xa + xb) / 2
        d.label(lx, y - 24, text, align="center", size=16, bg=True)
    save(d, name, title)


seq("SEQ_prodazha", "Последовательность: проведение продажи",
    [("u", "Продавец", "actor"), ("f", "Форма продажи", "box"), ("c", "Команда post_sale\n(Rust)", "box"),
     ("r", "Модуль правил\ncore::rules", "box"), ("db", "База данных\nSQLite", "box")],
    [(230, "u", "f", "сканирует штрихкод", "call"), (280, "f", "c", "find_item(штрихкод)", "call"),
     (330, "c", "db", "SELECT изделие, договор", "call"), (380, "db", "c", "изделие", "ret"),
     (430, "c", "f", "карточка изделия", "ret"), (490, "u", "f", "нажимает «Провести»", "call"),
     (540, "f", "c", "post_sale(документ)", "call"), (590, "c", "db", "BEGIN", "call"),
     (640, "c", "r", "check_sale(изделие, кол-во)", "call"), (690, "r", "c", "Ok или ошибка", "ret"),
     (780, "c", "db", "ROLLBACK", "call"), (830, "c", "f", "текст ошибки", "ret"),
     (920, "c", "r", "commission(цена, процент)", "call"), (970, "r", "c", "сумма вознаграждения", "ret"),
     (1020, "c", "db", "INSERT sale, sale_line; UPDATE item", "call"), (1070, "c", "db", "COMMIT", "call"),
     (1120, "c", "f", "номер документа", "ret"), (1180, "f", "u", "документ проведен", "ret")],
    1260, frames=[(30, 730, 1310, 480, "[правило нарушено]", "alt", [(860, "[иначе]")])])
seq("SEQ_mobile", "Последовательность: поиск изделия с телефона",
    [("u", "Продавец", "actor"), ("m", "Мобильное\nприложение", "box"), ("h", "HTTP-сервис\nнастольного прил.", "box"),
     ("db", "База данных\nSQLite", "box")],
    [(230, "u", "m", "сканирует штрихкод камерой", "call"), (290, "m", "h", "GET /api/items?barcode=…", "call"),
     (340, "h", "h", "проверить код подключения", "call"),
     (450, "h", "m", "401 Unauthorized", "ret"), (500, "m", "u", "«Нет доступа»", "ret"),
     (600, "h", "db", "SELECT изделие, мастер", "call"), (650, "db", "h", "строка изделия", "ret"),
     (700, "h", "m", "200 OK, JSON", "ret"), (750, "m", "u", "карточка изделия", "ret")],
    830, frames=[(30, 400, 1020, 380, "[код неверный]", "alt", [(530, "[иначе]")])])
print("ok")
