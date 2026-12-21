-- Схема базы данных «Учет комиссионной торговли “Ай Хыс”» (SQLite 3)
-- Файл создается из docs/db/model.py, вручную не править.
PRAGMA foreign_keys = ON;

-- Статусы мастеров
CREATE TABLE master_status (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 40)),
    PRIMARY KEY (id)
);

-- Способы выплаты
CREATE TABLE payout_method (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 40)),
    PRIMARY KEY (id)
);

-- Роли пользователей
CREATE TABLE user_role (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 30)),
    PRIMARY KEY (id)
);

-- Состояния изделий
CREATE TABLE item_status (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 30)),
    PRIMARY KEY (id)
);

-- Способы оплаты
CREATE TABLE payment_method (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 30)),
    PRIMARY KEY (id)
);

-- Виды украшений
CREATE TABLE jewelry_kind (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 40)),
    PRIMARY KEY (id)
);

-- Драгоценные металлы
CREATE TABLE metal (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 20)),
    PRIMARY KEY (id)
);

-- Категории изделий
CREATE TABLE category (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 60)),
    PRIMARY KEY (id)
);

-- Материалы
CREATE TABLE material (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 60)),
    PRIMARY KEY (id)
);

-- Виды вставок
CREATE TABLE insert_kind (
    id INTEGER NOT NULL,
    name TEXT NOT NULL CHECK ((length(name) <= 60)),
    PRIMARY KEY (id)
);

-- Мастера
CREATE TABLE master (
    id INTEGER NOT NULL,
    last_name TEXT NOT NULL CHECK ((length(last_name) <= 50)),
    first_name TEXT NOT NULL CHECK ((length(first_name) <= 50)),
    middle_name TEXT CHECK ((length(middle_name) <= 50)),
    phone TEXT NOT NULL CHECK ((length(phone) <= 20)),
    inn TEXT CHECK ((length(inn) <= 12) AND (inn IS NULL OR (length(inn) = 12 AND inn NOT GLOB '*[^0-9]*'))),
    status_id INTEGER NOT NULL,
    payout_method_id INTEGER NOT NULL,
    is_archived INTEGER NOT NULL CHECK ((is_archived IN (0, 1))),
    note TEXT CHECK ((length(note) <= 255)),
    PRIMARY KEY (id),
    FOREIGN KEY (status_id) REFERENCES master_status (id),
    FOREIGN KEY (payout_method_id) REFERENCES payout_method (id)
);

-- Пользователи
CREATE TABLE app_user (
    id INTEGER NOT NULL,
    login TEXT NOT NULL CHECK ((length(login) <= 30)),
    password_hash TEXT NOT NULL CHECK ((length(password_hash) <= 128)),
    last_name TEXT NOT NULL CHECK ((length(last_name) <= 50)),
    first_name TEXT NOT NULL CHECK ((length(first_name) <= 50)),
    role_id INTEGER NOT NULL,
    is_active INTEGER NOT NULL CHECK ((is_active IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (login),
    FOREIGN KEY (role_id) REFERENCES user_role (id)
);

-- Договоры комиссии
CREATE TABLE contract (
    id INTEGER NOT NULL,
    master_id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    signed_on TEXT NOT NULL CHECK ((length(signed_on) <= 10)),
    commission_bp INTEGER NOT NULL CHECK ((commission_bp BETWEEN 0 AND 10000)),
    is_active INTEGER NOT NULL CHECK ((is_active IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (master_id) REFERENCES master (id)
);

-- Приемы на комиссию
CREATE TABLE intake (
    id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 10)),
    contract_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    is_posted INTEGER NOT NULL CHECK ((is_posted IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (contract_id) REFERENCES contract (id),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Изделия
CREATE TABLE item (
    id INTEGER NOT NULL,
    intake_id INTEGER NOT NULL,
    line_no INTEGER NOT NULL,
    inventory_no TEXT NOT NULL CHECK ((length(inventory_no) <= 12)),
    name TEXT NOT NULL CHECK ((length(name) <= 100)),
    category_id INTEGER NOT NULL,
    material_id INTEGER NOT NULL,
    price_kop INTEGER NOT NULL CHECK ((price_kop > 0)),
    quantity INTEGER NOT NULL CHECK ((quantity > 0)),
    status_id INTEGER NOT NULL,
    description TEXT CHECK ((length(description) <= 255)),
    PRIMARY KEY (id),
    UNIQUE (inventory_no),
    UNIQUE (intake_id, line_no),
    FOREIGN KEY (intake_id) REFERENCES intake (id),
    FOREIGN KEY (category_id) REFERENCES category (id),
    FOREIGN KEY (material_id) REFERENCES material (id),
    FOREIGN KEY (status_id) REFERENCES item_status (id)
);

-- Украшения
CREATE TABLE jewelry (
    item_id INTEGER NOT NULL,
    kind_id INTEGER NOT NULL,
    size TEXT CHECK ((length(size) <= 10)),
    PRIMARY KEY (item_id),
    FOREIGN KEY (item_id) REFERENCES item (id),
    FOREIGN KEY (kind_id) REFERENCES jewelry_kind (id)
);

-- Сведения о драгоценном металле
CREATE TABLE precious_info (
    item_id INTEGER NOT NULL,
    metal_id INTEGER NOT NULL,
    fineness INTEGER NOT NULL CHECK ((fineness BETWEEN 100 AND 999)),
    weight_mg INTEGER NOT NULL CHECK ((weight_mg > 0)),
    uin TEXT CHECK ((length(uin) <= 32) AND (uin IS NULL OR (length(uin) BETWEEN 1 AND 32 AND uin NOT GLOB '*[^0-9A-Za-z]*'))),
    PRIMARY KEY (item_id),
    FOREIGN KEY (item_id) REFERENCES jewelry (item_id),
    FOREIGN KEY (metal_id) REFERENCES metal (id)
);

-- Вставки украшений
CREATE TABLE jewelry_insert (
    item_id INTEGER NOT NULL,
    line_no INTEGER NOT NULL,
    insert_kind_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL CHECK ((quantity > 0)),
    weight_mg INTEGER,
    PRIMARY KEY (item_id, line_no),
    FOREIGN KEY (item_id) REFERENCES jewelry (item_id),
    FOREIGN KEY (insert_kind_id) REFERENCES insert_kind (id)
);

-- Изменения цены
CREATE TABLE price_change (
    id INTEGER NOT NULL,
    item_id INTEGER NOT NULL,
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 10)),
    old_price_kop INTEGER NOT NULL,
    new_price_kop INTEGER NOT NULL CHECK ((new_price_kop > 0)),
    reason TEXT NOT NULL CHECK ((length(reason) <= 100)),
    user_id INTEGER NOT NULL,
    PRIMARY KEY (id),
    FOREIGN KEY (item_id) REFERENCES item (id),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Продажи
CREATE TABLE sale (
    id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 19)),
    payment_method_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    is_posted INTEGER NOT NULL CHECK ((is_posted IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (payment_method_id) REFERENCES payment_method (id),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Строки продажи
CREATE TABLE sale_line (
    id INTEGER NOT NULL,
    sale_id INTEGER NOT NULL,
    line_no INTEGER NOT NULL,
    item_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL CHECK ((quantity > 0)),
    price_kop INTEGER NOT NULL CHECK ((price_kop > 0)),
    commission_bp INTEGER NOT NULL,
    PRIMARY KEY (id),
    UNIQUE (sale_id, line_no),
    FOREIGN KEY (sale_id) REFERENCES sale (id),
    FOREIGN KEY (item_id) REFERENCES item (id)
);

-- Возвраты от покупателей
CREATE TABLE customer_return (
    id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 10)),
    reason TEXT NOT NULL CHECK ((length(reason) <= 100)),
    user_id INTEGER NOT NULL,
    is_posted INTEGER NOT NULL CHECK ((is_posted IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Строки возврата от покупателя
CREATE TABLE customer_return_line (
    return_id INTEGER NOT NULL,
    line_no INTEGER NOT NULL,
    sale_line_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL CHECK ((quantity > 0)),
    PRIMARY KEY (return_id, line_no),
    FOREIGN KEY (return_id) REFERENCES customer_return (id),
    FOREIGN KEY (sale_line_id) REFERENCES sale_line (id)
);

-- Возвраты мастерам
CREATE TABLE master_return (
    id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 10)),
    master_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    is_posted INTEGER NOT NULL CHECK ((is_posted IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (master_id) REFERENCES master (id),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Строки возврата мастеру
CREATE TABLE master_return_line (
    return_id INTEGER NOT NULL,
    line_no INTEGER NOT NULL,
    item_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL CHECK ((quantity > 0)),
    PRIMARY KEY (return_id, line_no),
    FOREIGN KEY (return_id) REFERENCES master_return (id),
    FOREIGN KEY (item_id) REFERENCES item (id)
);

-- Списания
CREATE TABLE write_off (
    id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 10)),
    item_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL CHECK ((quantity > 0)),
    reason TEXT NOT NULL CHECK ((length(reason) <= 100)),
    user_id INTEGER NOT NULL,
    is_posted INTEGER NOT NULL CHECK ((is_posted IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (item_id) REFERENCES item (id),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Выплаты мастерам
CREATE TABLE payout (
    id INTEGER NOT NULL,
    number TEXT NOT NULL CHECK ((length(number) <= 20)),
    doc_date TEXT NOT NULL CHECK ((length(doc_date) <= 10)),
    master_id INTEGER NOT NULL,
    amount_kop INTEGER NOT NULL CHECK ((amount_kop > 0)),
    payout_method_id INTEGER NOT NULL,
    user_id INTEGER NOT NULL,
    is_posted INTEGER NOT NULL CHECK ((is_posted IN (0, 1))),
    PRIMARY KEY (id),
    UNIQUE (number),
    FOREIGN KEY (master_id) REFERENCES master (id),
    FOREIGN KEY (payout_method_id) REFERENCES payout_method (id),
    FOREIGN KEY (user_id) REFERENCES app_user (id)
);

-- Настройки программы
CREATE TABLE app_setting (
    key TEXT NOT NULL CHECK ((length(key) <= 40)),
    value TEXT NOT NULL CHECK ((length(value) <= 255)),
    PRIMARY KEY (key)
);

INSERT INTO master_status (id, name) VALUES (1, 'Физическое лицо'), (2, 'Самозанятый'), (3, 'Индивидуальный предприниматель');
INSERT INTO payout_method (id, name) VALUES (1, 'Наличные'), (2, 'Перевод на карту'), (3, 'Перевод на расчетный счет');
INSERT INTO user_role (id, name) VALUES (1, 'Администратор'), (2, 'Продавец');
INSERT INTO item_status (id, name) VALUES (1, 'В продаже'), (2, 'Продано'), (3, 'Возвращено мастеру'), (4, 'Списано');
INSERT INTO payment_method (id, name) VALUES (1, 'Наличные'), (2, 'Банковская карта');
INSERT INTO jewelry_kind (id, name) VALUES (1, 'Кольцо'), (2, 'Серьги'), (3, 'Подвеска'), (4, 'Браслет'), (5, 'Бусы'), (6, 'Брошь'), (7, 'Нагрудное украшение'), (8, 'Накосное украшение'), (9, 'Другое');
INSERT INTO metal (id, name) VALUES (1, 'Серебро'), (2, 'Золото'), (3, 'Платина'), (4, 'Палладий');

CREATE INDEX idx_item_status ON item (status_id);
CREATE INDEX idx_sale_line_item ON sale_line (item_id);
CREATE INDEX idx_contract_master ON contract (master_id);
