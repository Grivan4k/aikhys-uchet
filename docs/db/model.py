# Единая модель базы данных: из нее строятся SQL-схема, ER-диаграмма и словарь данных.
# Поле: (имя, тип, ключ, ссылка, обязательное, описание)

def F(name, typ, desc, key="", ref=None, req=True):
    return dict(name=name, type=typ, key=key, ref=ref, req=req, desc=desc)


def PK(desc="Идентификатор записи"):
    return F("id", "INTEGER", desc, "PK")


TABLES = [
    # ---------- классификаторы (перечисления) ----------
    dict(name="master_status", ru="Статусы мастеров", kind="enum",
         fields=[PK(), F("name", "TEXT(40)", "Наименование статуса")],
         values=["Физическое лицо", "Самозанятый", "Индивидуальный предприниматель"]),
    dict(name="payout_method", ru="Способы выплаты", kind="enum",
         fields=[PK(), F("name", "TEXT(40)", "Наименование способа")],
         values=["Наличные", "Перевод на карту", "Перевод на расчетный счет"]),
    dict(name="user_role", ru="Роли пользователей", kind="enum",
         fields=[PK(), F("name", "TEXT(30)", "Наименование роли")],
         values=["Администратор", "Продавец"]),
    dict(name="item_status", ru="Состояния изделий", kind="enum",
         fields=[PK(), F("name", "TEXT(30)", "Наименование состояния")],
         values=["В продаже", "Продано", "Возвращено мастеру", "Списано"]),
    dict(name="payment_method", ru="Способы оплаты", kind="enum",
         fields=[PK(), F("name", "TEXT(30)", "Наименование способа")],
         values=["Наличные", "Банковская карта"]),
    dict(name="jewelry_kind", ru="Виды украшений", kind="enum",
         fields=[PK(), F("name", "TEXT(40)", "Наименование вида")],
         values=["Кольцо", "Серьги", "Подвеска", "Браслет", "Бусы", "Брошь", "Нагрудное украшение", "Накосное украшение", "Другое"]),
    dict(name="metal", ru="Драгоценные металлы", kind="enum",
         fields=[PK(), F("name", "TEXT(20)", "Наименование металла")],
         values=["Серебро", "Золото", "Платина", "Палладий"]),
    # ---------- справочники ----------
    dict(name="category", ru="Категории изделий", kind="ref",
         fields=[PK(), F("name", "TEXT(60)", "Наименование категории")]),
    dict(name="material", ru="Материалы", kind="ref",
         fields=[PK(), F("name", "TEXT(60)", "Наименование материала")]),
    dict(name="insert_kind", ru="Виды вставок", kind="ref",
         fields=[PK(), F("name", "TEXT(60)", "Наименование вставки (камень, бусина и т. п.)")]),
    dict(name="master", ru="Мастера", kind="ref",
         fields=[PK(),
                 F("last_name", "TEXT(50)", "Фамилия"),
                 F("first_name", "TEXT(50)", "Имя"),
                 F("middle_name", "TEXT(50)", "Отчество", req=False),
                 F("phone", "TEXT(20)", "Телефон"),
                 F("inn", "TEXT(12)", "ИНН физического лица (12 цифр)", req=False),
                 F("status_id", "INTEGER", "Статус мастера", "FK", "master_status"),
                 F("payout_method_id", "INTEGER", "Способ выплаты", "FK", "payout_method"),
                 F("is_archived", "INTEGER", "Признак архивной записи (0 или 1)"),
                 F("note", "TEXT(255)", "Примечание", req=False)]),
    dict(name="app_user", ru="Пользователи", kind="ref",
         fields=[PK(),
                 F("login", "TEXT(30)", "Логин, уникальный"),
                 F("password_hash", "TEXT(128)", "Хеш пароля Argon2"),
                 F("last_name", "TEXT(50)", "Фамилия"),
                 F("first_name", "TEXT(50)", "Имя"),
                 F("role_id", "INTEGER", "Роль", "FK", "user_role"),
                 F("is_active", "INTEGER", "Признак активной учетной записи (0 или 1)")]),
    dict(name="contract", ru="Договоры комиссии", kind="ref",
         fields=[PK(),
                 F("master_id", "INTEGER", "Мастер", "FK", "master"),
                 F("number", "TEXT(20)", "Номер договора"),
                 F("signed_on", "TEXT(10)", "Дата заключения (ГГГГ-ММ-ДД)"),
                 F("commission_bp", "INTEGER", "Процент вознаграждения в сотых долях процента (2500 = 25 %)"),
                 F("is_active", "INTEGER", "Признак действующего договора (0 или 1)")]),
    # ---------- документы и изделия ----------
    dict(name="intake", ru="Приемы на комиссию", kind="doc",
         fields=[PK(),
                 F("number", "TEXT(20)", "Номер документа"),
                 F("doc_date", "TEXT(10)", "Дата документа"),
                 F("contract_id", "INTEGER", "Договор комиссии", "FK", "contract"),
                 F("user_id", "INTEGER", "Пользователь, оформивший документ", "FK", "app_user"),
                 F("is_posted", "INTEGER", "Признак проведения (0 или 1)")]),
    dict(name="item", ru="Изделия", kind="doc",
         fields=[PK(),
                 F("intake_id", "INTEGER", "Документ приема", "FK", "intake"),
                 F("line_no", "INTEGER", "Номер строки в документе приема"),
                 F("inventory_no", "TEXT(12)", "Инвентарный номер, уникальный"),
                 F("name", "TEXT(100)", "Наименование изделия"),
                 F("category_id", "INTEGER", "Категория", "FK", "category"),
                 F("material_id", "INTEGER", "Основной материал", "FK", "material"),
                 F("price_kop", "INTEGER", "Текущая цена мастера, коп."),
                 F("quantity", "INTEGER", "Количество, принятое на комиссию"),
                 F("status_id", "INTEGER", "Состояние изделия", "FK", "item_status"),
                 F("description", "TEXT(255)", "Описание", req=False)]),
    dict(name="jewelry", ru="Украшения", kind="doc",
         fields=[F("item_id", "INTEGER", "Изделие", "PK, FK", "item"),
                 F("kind_id", "INTEGER", "Вид украшения", "FK", "jewelry_kind"),
                 F("size", "TEXT(10)", "Размер (кольца, длина цепочки)", req=False)]),
    dict(name="precious_info", ru="Сведения о драгоценном металле", kind="doc",
         fields=[F("item_id", "INTEGER", "Украшение", "PK, FK", "jewelry"),
                 F("metal_id", "INTEGER", "Металл", "FK", "metal"),
                 F("fineness", "INTEGER", "Проба"),
                 F("weight_mg", "INTEGER", "Масса изделия, мг"),
                 F("uin", "TEXT(32)", "УИН в ГИИС ДМДК (цифры и латинские буквы)", req=False)]),
    dict(name="jewelry_insert", ru="Вставки украшений", kind="line",
         fields=[F("item_id", "INTEGER", "Украшение", "PK, FK", "jewelry"),
                 F("line_no", "INTEGER", "Номер строки", "PK"),
                 F("insert_kind_id", "INTEGER", "Вид вставки", "FK", "insert_kind"),
                 F("quantity", "INTEGER", "Количество вставок"),
                 F("weight_mg", "INTEGER", "Общая масса вставок, мг", req=False)]),
    dict(name="price_change", ru="Изменения цены", kind="doc",
         fields=[PK(),
                 F("item_id", "INTEGER", "Изделие", "FK", "item"),
                 F("doc_date", "TEXT(10)", "Дата изменения"),
                 F("old_price_kop", "INTEGER", "Прежняя цена, коп."),
                 F("new_price_kop", "INTEGER", "Новая цена, коп."),
                 F("reason", "TEXT(100)", "Основание (заявление мастера)"),
                 F("user_id", "INTEGER", "Пользователь", "FK", "app_user")]),
    dict(name="sale", ru="Продажи", kind="doc",
         fields=[PK(),
                 F("number", "TEXT(20)", "Номер документа"),
                 F("doc_date", "TEXT(19)", "Дата и время продажи"),
                 F("payment_method_id", "INTEGER", "Способ оплаты", "FK", "payment_method"),
                 F("user_id", "INTEGER", "Продавец", "FK", "app_user"),
                 F("is_posted", "INTEGER", "Признак проведения (0 или 1)")]),
    dict(name="sale_line", ru="Строки продажи", kind="line",
         fields=[PK(),
                 F("sale_id", "INTEGER", "Документ продажи", "FK", "sale"),
                 F("line_no", "INTEGER", "Номер строки"),
                 F("item_id", "INTEGER", "Изделие", "FK", "item"),
                 F("quantity", "INTEGER", "Количество"),
                 F("price_kop", "INTEGER", "Цена продажи, коп."),
                 F("commission_bp", "INTEGER", "Процент вознаграждения на дату продажи, сотые доли")]),
    dict(name="customer_return", ru="Возвраты от покупателей", kind="doc",
         fields=[PK(),
                 F("number", "TEXT(20)", "Номер документа"),
                 F("doc_date", "TEXT(10)", "Дата возврата"),
                 F("reason", "TEXT(100)", "Причина возврата"),
                 F("user_id", "INTEGER", "Пользователь", "FK", "app_user"),
                 F("is_posted", "INTEGER", "Признак проведения (0 или 1)")]),
    dict(name="customer_return_line", ru="Строки возврата от покупателя", kind="line",
         fields=[F("return_id", "INTEGER", "Документ возврата", "PK, FK", "customer_return"),
                 F("line_no", "INTEGER", "Номер строки", "PK"),
                 F("sale_line_id", "INTEGER", "Строка продажи", "FK", "sale_line"),
                 F("quantity", "INTEGER", "Количество")]),
    dict(name="master_return", ru="Возвраты мастерам", kind="doc",
         fields=[PK(),
                 F("number", "TEXT(20)", "Номер документа"),
                 F("doc_date", "TEXT(10)", "Дата возврата"),
                 F("master_id", "INTEGER", "Мастер", "FK", "master"),
                 F("user_id", "INTEGER", "Пользователь", "FK", "app_user"),
                 F("is_posted", "INTEGER", "Признак проведения (0 или 1)")]),
    dict(name="master_return_line", ru="Строки возврата мастеру", kind="line",
         fields=[F("return_id", "INTEGER", "Документ возврата", "PK, FK", "master_return"),
                 F("line_no", "INTEGER", "Номер строки", "PK"),
                 F("item_id", "INTEGER", "Изделие", "FK", "item"),
                 F("quantity", "INTEGER", "Количество")]),
    dict(name="write_off", ru="Списания", kind="doc",
         fields=[PK(),
                 F("number", "TEXT(20)", "Номер документа"),
                 F("doc_date", "TEXT(10)", "Дата списания"),
                 F("item_id", "INTEGER", "Изделие", "FK", "item"),
                 F("quantity", "INTEGER", "Количество"),
                 F("reason", "TEXT(100)", "Причина (утрата, порча)"),
                 F("user_id", "INTEGER", "Пользователь", "FK", "app_user"),
                 F("is_posted", "INTEGER", "Признак проведения (0 или 1)")]),
    dict(name="payout", ru="Выплаты мастерам", kind="doc",
         fields=[PK(),
                 F("number", "TEXT(20)", "Номер документа"),
                 F("doc_date", "TEXT(10)", "Дата выплаты"),
                 F("master_id", "INTEGER", "Мастер", "FK", "master"),
                 F("amount_kop", "INTEGER", "Сумма выплаты, коп."),
                 F("payout_method_id", "INTEGER", "Способ выплаты", "FK", "payout_method"),
                 F("user_id", "INTEGER", "Администратор", "FK", "app_user"),
                 F("is_posted", "INTEGER", "Признак проведения (0 или 1)")]),
    dict(name="app_setting", ru="Настройки программы", kind="ref",
         fields=[F("key", "TEXT(40)", "Ключ настройки", "PK"),
                 F("value", "TEXT(255)", "Значение настройки")]),
]

BYNAME = {t["name"]: t for t in TABLES}

UNIQUE = {"app_user": ["login"], "item": ["inventory_no"], "intake": ["number"], "sale": ["number"],
          "customer_return": ["number"], "master_return": ["number"], "write_off": ["number"],
          "payout": ["number"], "contract": ["number"]}
UNIQUE_PAIRS = {"item": [("intake_id", "line_no")], "sale_line": [("sale_id", "line_no")]}
CHECKS = {
    ("contract", "commission_bp"): "commission_bp BETWEEN 0 AND 10000",
    ("item", "price_kop"): "price_kop > 0",
    ("item", "quantity"): "quantity > 0",
    ("sale_line", "quantity"): "quantity > 0",
    ("sale_line", "price_kop"): "price_kop > 0",
    ("customer_return_line", "quantity"): "quantity > 0",
    ("master_return_line", "quantity"): "quantity > 0",
    ("write_off", "quantity"): "quantity > 0",
    ("payout", "amount_kop"): "amount_kop > 0",
    ("price_change", "new_price_kop"): "new_price_kop > 0",
    ("precious_info", "fineness"): "fineness BETWEEN 100 AND 999",
    ("precious_info", "weight_mg"): "weight_mg > 0",
    ("jewelry_insert", "quantity"): "quantity > 0",
    ("master", "inn"): "inn IS NULL OR (length(inn) = 12 AND inn NOT GLOB '*[^0-9]*')",
    ("precious_info", "uin"): "uin IS NULL OR (length(uin) BETWEEN 1 AND 32 AND uin NOT GLOB '*[^0-9A-Za-z]*')",
}


def check_1nf():
    """Автопроверка модели: PK есть, нет составных полей и повторяющихся групп, FK на PK, нет циклов."""
    import re
    errors = []
    for t in TABLES:
        keys = [f for f in t["fields"] if "PK" in f["key"]]
        if not keys:
            errors.append("нет PK: " + t["name"])
        for f in t["fields"]:
            n = f["name"]
            if n in ("fio", "full_name", "address", "items", "composition"):
                errors.append("составное поле %s.%s" % (t["name"], n))
            if re.search(r"\d$", n):
                errors.append("повторяющаяся группа %s.%s" % (t["name"], n))
            if f["ref"]:
                if f["ref"] not in BYNAME:
                    errors.append("FK на несуществующую таблицу %s.%s" % (t["name"], n))
                elif not [g for g in BYNAME[f["ref"]]["fields"] if "PK" in g["key"]]:
                    errors.append("FK не на PK %s.%s" % (t["name"], n))
                if f["ref"] == t["name"]:
                    errors.append("ссылка на себя " + t["name"])
    # циклы
    graph = {t["name"]: {f["ref"] for f in t["fields"] if f["ref"]} for t in TABLES}
    state = {}

    def dfs(v):
        state[v] = 1
        for w in graph[v]:
            if state.get(w) == 1:
                errors.append("цикл через " + w)
            elif w not in state:
                dfs(w)
        state[v] = 2
    for v in graph:
        if v not in state:
            dfs(v)
    return errors


def sql_type(t):
    return "INTEGER" if t == "INTEGER" else "TEXT"


def to_sql():
    out = ["-- Схема базы данных «Учет комиссионной торговли “Ай Хыс”» (SQLite 3)",
           "-- Файл создается из docs/db/model.py, вручную не править.", "PRAGMA foreign_keys = ON;", ""]
    for t in TABLES:
        cols, pks, fks = [], [], []
        for f in t["fields"]:
            line = "    %s %s" % (f["name"], sql_type(f["type"]))
            if f["req"]:
                line += " NOT NULL"
            m = __import__("re").match(r"TEXT\((\d+)\)", f["type"])
            chk = []
            if m:
                chk.append("length(%s) <= %s" % (f["name"], m.group(1)))
            if (t["name"], f["name"]) in CHECKS:
                chk.append(CHECKS[(t["name"], f["name"])])
            if f["name"].startswith("is_"):
                chk.append("%s IN (0, 1)" % f["name"])
            if chk:
                line += " CHECK (%s)" % " AND ".join("(%s)" % c for c in chk)
            cols.append(line)
            if "PK" in f["key"]:
                pks.append(f["name"])
            if f["ref"]:
                ref_pk = [g["name"] for g in BYNAME[f["ref"]]["fields"] if "PK" in g["key"]][0]
                fks.append("    FOREIGN KEY (%s) REFERENCES %s (%s)" % (f["name"], f["ref"], ref_pk))
        cons = ["    PRIMARY KEY (%s)" % ", ".join(pks)]
        for u in UNIQUE.get(t["name"], []):
            cons.append("    UNIQUE (%s)" % u)
        for a, b in UNIQUE_PAIRS.get(t["name"], []):
            cons.append("    UNIQUE (%s, %s)" % (a, b))
        out.append("-- %s" % t["ru"])
        out.append("CREATE TABLE %s (\n%s\n);" % (t["name"], ",\n".join(cols + cons + fks)))
        out.append("")
    for t in TABLES:
        if t.get("values"):
            vals = ", ".join("(%d, '%s')" % (i + 1, v) for i, v in enumerate(t["values"]))
            out.append("INSERT INTO %s (id, name) VALUES %s;" % (t["name"], vals))
    out.append("")
    out.append("CREATE INDEX idx_item_status ON item (status_id);")
    out.append("CREATE INDEX idx_sale_line_item ON sale_line (item_id);")
    out.append("CREATE INDEX idx_contract_master ON contract (master_id);")
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    e = check_1nf()
    print("1НФ:", "ok" if not e else e)
    open("schema.sql", "w", encoding="utf-8").write(to_sql())
