//! Единая точка вызова команд интерфейса: rpc(метод, аргументы).
//! Tauri передает сюда вызовы из окна; права проверяются здесь, а не только в интерфейсе.

use crate::{now, today, AppState};
use aikhys_core::docs::{
    self, CustomerReturnIn, MasterReturnIn, PayoutIn, SaleIn, SaleLineIn, WriteOffIn,
};
use aikhys_core::items::{self, IntakeIn, ItemFilter};
use aikhys_core::masters::{self, ContractIn, MasterIn};
use aikhys_core::users::{self, User, UserIn};
use aikhys_core::{db, drafts, money, refs, reports, AppError};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

type R = Result<Value, AppError>;

fn arg<T: DeserializeOwned>(v: &Value) -> Result<T, AppError> {
    serde_json::from_value(v.clone())
        .map_err(|e| AppError::Validation(format!("Неверные данные запроса: {e}")))
}

fn ok<T: serde::Serialize>(v: T) -> R {
    Ok(serde_json::to_value(v).expect("serialize"))
}

#[derive(Deserialize)]
struct Id {
    id: i64,
}

#[derive(Deserialize)]
struct Period {
    from: String,
    to: String,
}

fn secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Вызов команды. Возвращает JSON или текст ошибки для показа пользователю.
pub fn call(state: &AppState, method: &str, args: Value) -> Result<Value, String> {
    dispatch(state, method, &args).map_err(|e| e.to_string())
}

pub fn dispatch(state: &AppState, method: &str, a: &Value) -> R {
    let mut conn = state.db.lock().unwrap();
    // команды без входа в программу
    match method {
        "setup.needed" => return ok(users::count(&conn)? == 0),
        "setup.create_admin" => {
            if users::count(&conn)? > 0 {
                return Err(AppError::Forbidden);
            }
            let mut u: UserIn = arg(a)?;
            u.role_id = users::ROLE_ADMIN;
            users::create(&conn, &u)?;
            return ok(true);
        }
        "auth.login" => {
            #[derive(Deserialize)]
            struct L {
                login: String,
                password: String,
            }
            let l: L = arg(a)?;
            let mut g = state.guard.lock().unwrap();
            g.check(secs())?;
            return match users::login(&conn, &l.login, &l.password) {
                Ok(u) => {
                    g.succeeded();
                    *state.user.lock().unwrap() = Some(u.clone());
                    ok(u)
                }
                Err(e) => {
                    g.failed(secs());
                    Err(e)
                }
            };
        }
        "auth.me" => return ok(state.user.lock().unwrap().clone()),
        "auth.logout" => {
            *state.user.lock().unwrap() = None;
            return ok(true);
        }
        _ => {}
    }
    let user: User = state
        .user
        .lock()
        .unwrap()
        .clone()
        .ok_or(AppError::Auth("Войдите в программу".into()))?;
    let admin = || {
        if user.is_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    };
    let uid = user.id;

    match method {
        // ---------- справочники ----------
        "refs.list" => {
            #[derive(Deserialize)]
            struct T {
                table: String,
            }
            ok(refs::list(&conn, &arg::<T>(a)?.table)?)
        }
        "refs.add" => {
            #[derive(Deserialize)]
            struct T {
                table: String,
                name: String,
            }
            let t: T = arg(a)?;
            ok(refs::add(&conn, &t.table, &t.name)?)
        }
        // ---------- мастера ----------
        "masters.list" => {
            #[derive(Deserialize)]
            struct Q {
                #[serde(default)]
                query: String,
                #[serde(default)]
                archived: bool,
            }
            let q: Q = arg(a)?;
            let list = masters::list(&conn, &q.query, q.archived)?;
            let rows: Vec<Value> = list
                .into_iter()
                .map(|m| {
                    let d = docs::debt(&conn, m.id, "9999-12-31").unwrap_or(0);
                    let c = masters::active_contract(&conn, m.id).ok().flatten();
                    json!({"master": m, "debt": money::format_rub(d), "debt_kop": d, "contract": c})
                })
                .collect();
            ok(rows)
        }
        "masters.get" => {
            let id = arg::<Id>(a)?.id;
            let m = masters::get(&conn, id)?;
            let on_sale = items::search(
                &conn,
                &ItemFilter {
                    master_id: Some(id),
                    only_available: true,
                    ..Default::default()
                },
                10_000,
            )?
            .len();
            let (sold, _, _, _, _) = docs::master_totals(&conn, id, "0000-01-01", "9999-12-31")?;
            let d = docs::debt(&conn, id, "9999-12-31")?;
            ok(
                json!({"master": m, "contracts": masters::contracts(&conn, id)?, "on_sale": on_sale, "sold": sold,
                      "debt": money::format_rub(d), "debt_kop": d}),
            )
        }
        "masters.save" => {
            admin()?;
            #[derive(Deserialize)]
            struct S {
                id: Option<i64>,
                data: MasterIn,
            }
            let s: S = arg(a)?;
            match s.id {
                Some(id) => {
                    masters::update(&conn, id, &s.data)?;
                    ok(id)
                }
                None => ok(masters::create(&conn, &s.data)?),
            }
        }
        "masters.archive" => {
            admin()?;
            #[derive(Deserialize)]
            struct S {
                id: i64,
                archived: bool,
            }
            let s: S = arg(a)?;
            masters::set_archived(&conn, s.id, s.archived)?;
            ok(true)
        }
        "contracts.add" => {
            admin()?;
            ok(masters::add_contract(&mut conn, &arg::<ContractIn>(a)?)?)
        }
        // ---------- прием и изделия ----------
        "intake.post" | "intake.save" => {
            // id – номер записанного черновика, если прием открыт из журнала
            #[derive(Deserialize)]
            struct D {
                id: Option<i64>,
                #[serde(flatten)]
                doc: IntakeIn,
            }
            let mut d: D = arg(a)?;
            if d.doc.doc_date.is_empty() {
                d.doc.doc_date = today();
            }
            let id = drafts::save_intake(&mut conn, uid, &d.doc, d.id)?;
            if method == "intake.post" {
                items::post_intake(&conn, id)?;
            }
            ok(intake_doc(&conn, id)?)
        }
        "intake.form" => {
            let id = arg::<Id>(a)?.id;
            let (master_id, d) = drafts::intake_form(&conn, id)?;
            ok(json!({"id": id, "master_id": master_id, "doc": d}))
        }
        "intake.get" => ok(intake_doc(&conn, arg::<Id>(a)?.id)?),
        "items.search" => ok(items::search(&conn, &arg::<ItemFilter>(a)?, 500)?),
        "items.card" => {
            let id = arg::<Id>(a)?.id;
            ok(json!({"item": items::card(&conn, id)?, "prices": items::price_history(&conn, id)?}))
        }
        "items.by_barcode" => {
            #[derive(Deserialize)]
            struct C {
                code: String,
            }
            ok(items::by_barcode(&conn, &arg::<C>(a)?.code)?)
        }
        "items.set_uin" => {
            #[derive(Deserialize)]
            struct U {
                id: i64,
                uin: String,
            }
            let u: U = arg(a)?;
            items::set_uin(&conn, u.id, &u.uin)?;
            ok(true)
        }
        "items.change_price" => {
            #[derive(Deserialize)]
            struct P {
                id: i64,
                price: String,
                reason: String,
            }
            let p: P = arg(a)?;
            items::change_price(&mut conn, uid, p.id, &p.price, &p.reason, &today())?;
            ok(true)
        }
        // ---------- продажа и возвраты ----------
        "sale.preview" => {
            let l: SaleLineIn = arg(a)?;
            ok(docs::preview_line(&conn, l.item_id, l.quantity)?)
        }
        "sale.post" | "sale.save" => {
            #[derive(Deserialize)]
            struct S {
                id: Option<i64>,
                payment_method_id: i64,
                lines: Vec<SaleLineIn>,
            }
            let s: S = arg(a)?;
            let doc = SaleIn {
                payment_method_id: s.payment_method_id,
                doc_date: now(),
                lines: s.lines,
            };
            let p = if method == "sale.post" {
                drafts::post_sale(&mut conn, uid, &doc, s.id)?
            } else {
                drafts::save_sale(&mut conn, uid, &doc, s.id)?
            };
            ok(sale_doc(&conn, p.id)?)
        }
        "sale.form" => {
            let id = arg::<Id>(a)?.id;
            let pm: i64 = conn.query_row(
                "SELECT payment_method_id FROM sale WHERE id = ?1",
                [id],
                |r| r.get(0),
            )?;
            let lines: Vec<Value> = drafts::sale_lines(&conn, id)?
                .into_iter()
                .map(|(item_id, quantity)| json!({"item_id": item_id, "quantity": quantity}))
                .collect();
            ok(json!({"id": id, "payment_method_id": pm, "lines": lines}))
        }
        "sale.get" => ok(sale_doc(&conn, arg::<Id>(a)?.id)?),
        "returns.customer" => {
            let mut d: CustomerReturnIn = arg(a)?;
            d.doc_date = today();
            ok(docs::post_customer_return(&mut conn, uid, &d)?)
        }
        "returns.master" => {
            let mut d: MasterReturnIn = arg(a)?;
            d.doc_date = today();
            ok(docs::post_master_return(&mut conn, uid, &d)?)
        }
        "writeoff.post" => {
            admin()?;
            let mut d: WriteOffIn = arg(a)?;
            d.doc_date = today();
            ok(docs::post_write_off(&mut conn, uid, &d)?)
        }
        "payout.post" => {
            admin()?;
            let mut d: PayoutIn = arg(a)?;
            d.doc_date = today();
            ok(docs::post_payout(&mut conn, uid, &d)?)
        }
        "docs.unpost" => {
            admin()?;
            #[derive(Deserialize)]
            struct U {
                kind: String,
                id: i64,
            }
            let u: U = arg(a)?;
            docs::unpost(&mut conn, &u.kind, u.id)?;
            ok(true)
        }
        "docs.repost" | "docs.delete" => {
            #[derive(Deserialize)]
            struct U {
                kind: String,
                id: i64,
            }
            let u: U = arg(a)?;
            // черновики продажи и приема ведет и продавец, остальные документы – администратор
            if u.kind != "sale" && u.kind != "intake" {
                admin()?;
            }
            if method == "docs.repost" {
                drafts::repost(&mut conn, &u.kind, u.id)?;
            } else {
                drafts::delete(&mut conn, &u.kind, u.id)?;
            }
            ok(true)
        }
        // ---------- отчеты ----------
        "reports.reminders" => ok(reports::reminders(&conn, &today())?),
        "reports.day" => ok(reports::day_sales(&conn, &today())?),
        "reports.stock" => ok(reports::stock(&conn)?),
        "reports.stock_masters" => ok(reports::stock_by_master(&conn)?),
        "reports.sales" => {
            let p: Period = arg(a)?;
            ok(reports::sales(&conn, &p.from, &p.to)?)
        }
        "reports.debts" => {
            let p: Period = arg(a)?;
            ok(reports::debts(&conn, &p.from, &p.to)?)
        }
        "reports.commission" => {
            #[derive(Deserialize)]
            struct C {
                master_id: i64,
                from: String,
                to: String,
            }
            let c: C = arg(a)?;
            ok(reports::commission_report(
                &conn,
                c.master_id,
                &c.from,
                &c.to,
            )?)
        }
        "journal.list" => {
            #[derive(Deserialize)]
            struct J {
                kind: Option<String>,
                from: String,
                to: String,
                master_id: Option<i64>,
            }
            let j: J = arg(a)?;
            ok(reports::journal(
                &conn,
                j.kind.as_deref().filter(|k| !k.is_empty()),
                &j.from,
                &j.to,
                j.master_id,
            )?)
        }
        // ---------- сервис ----------
        "users.list" => {
            admin()?;
            ok(users::list(&conn)?)
        }
        "users.create" => {
            admin()?;
            ok(users::create(&conn, &arg::<UserIn>(a)?)?)
        }
        "users.set_active" => {
            admin()?;
            #[derive(Deserialize)]
            struct S {
                id: i64,
                active: bool,
            }
            let s: S = arg(a)?;
            users::set_active(&conn, s.id, s.active)?;
            ok(true)
        }
        "users.set_password" => {
            #[derive(Deserialize)]
            struct S {
                id: i64,
                password: String,
            }
            let s: S = arg(a)?;
            if s.id != uid {
                admin()?;
            }
            users::set_password(&conn, s.id, &s.password)?;
            ok(true)
        }
        "backup.create" => {
            admin()?;
            #[derive(Deserialize)]
            struct B {
                dir: String,
            }
            let b: B = arg(a)?;
            let name = format!(
                "aikhys-{}.db",
                chrono::Local::now().format("%Y-%m-%d_%H-%M")
            );
            let path = std::path::Path::new(&b.dir).join(name);
            db::backup(&conn, &path.to_string_lossy())?;
            ok(path.to_string_lossy())
        }
        "backup.restore" => {
            admin()?;
            #[derive(Deserialize)]
            struct B {
                path: String,
            }
            let b: B = arg(a)?;
            // перед восстановлением сохраняется копия текущей базы рядом с рабочим файлом
            let dir = std::path::Path::new(&state.db_path)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_default();
            let safety = dir.join(format!(
                "aikhys-before-restore-{}.db",
                chrono::Local::now().format("%Y-%m-%d_%H-%M-%S")
            ));
            if std::path::Path::new(&b.path) == std::path::Path::new(&state.db_path) {
                return Err(AppError::Validation("Выбран файл рабочей базы".into()));
            }
            db::backup(&conn, &safety.to_string_lossy())?;
            db::restore(&mut conn, &b.path)?;
            // в восстановленной базе могут быть другие пользователи – нужен повторный вход
            *state.user.lock().unwrap() = None;
            ok(json!({"safety_copy": safety.to_string_lossy()}))
        }
        "mobile.info" => ok(
            json!({"code": crate::mobile_code(&conn)?, "port": crate::mobile::PORT,
                                   "addresses": crate::mobile::local_addresses()}),
        ),
        "mobile.new_code" => {
            admin()?;
            let code = crate::new_code();
            refs::set_setting(&conn, "mobile_code", &code)?;
            ok(code)
        }
        _ => Err(AppError::Validation(format!(
            "Неизвестная команда {method}"
        ))),
    }
}

fn intake_doc(conn: &rusqlite::Connection, id: i64) -> Result<Value, AppError> {
    let (number, date, contract_id, posted): (String, String, i64, i64) = conn.query_row(
        "SELECT number, doc_date, contract_id, is_posted FROM intake WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let master_id: i64 = conn.query_row(
        "SELECT master_id FROM contract WHERE id = ?1",
        [contract_id],
        |r| r.get(0),
    )?;
    let mut st = conn.prepare("SELECT id FROM item WHERE intake_id = ?1 ORDER BY line_no")?;
    let ids: Vec<i64> = st
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let lines = ids
        .into_iter()
        .map(|i| items::card(conn, i))
        .collect::<Result<Vec<_>, _>>()?;
    let total: i64 = lines.iter().map(|l| l.price_kop * l.quantity).sum();
    ok(
        json!({"id": id, "number": number, "date": date, "posted": posted == 1, "master": masters::get(conn, master_id)?,
              "contract": masters::contracts(conn, master_id)?.into_iter().find(|c| c.id == contract_id),
              "lines": lines, "total": money::format_rub(total)}),
    )
}

fn sale_doc(conn: &rusqlite::Connection, id: i64) -> Result<Value, AppError> {
    let (number, date, pm, posted): (String, String, String, i64) = conn.query_row(
        "SELECT s.number, s.doc_date, p.name, s.is_posted FROM sale s JOIN payment_method p ON p.id = s.payment_method_id WHERE s.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let mut st = conn.prepare(
        "SELECT sl.id, sl.line_no, i.inventory_no, i.name, sl.quantity, sl.price_kop, sl.commission_bp,
                COALESCE((SELECT SUM(rl.quantity) FROM customer_return_line rl JOIN customer_return r ON r.id = rl.return_id
                          WHERE r.is_posted = 1 AND rl.sale_line_id = sl.id), 0)
         FROM sale_line sl JOIN item i ON i.id = sl.item_id WHERE sl.sale_id = ?1 ORDER BY sl.line_no",
    )?;
    type Row = (i64, i64, String, String, i64, i64, i64, i64);
    let raw: Vec<Row> = st
        .query_map([id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let total: i64 = raw.iter().map(|r| r.5 * r.4).sum();
    let lines: Vec<Value> = raw
        .into_iter()
        .map(|(lid, no, inv, name, q, p, _bp, ret)| {
            json!({"id": lid, "line_no": no, "inventory_no": inv, "name": name, "quantity": q, "returned": ret,
                   "price": money::format_rub(p), "sum": money::format_rub(p * q)})
        })
        .collect();
    ok(
        json!({"id": id, "number": number, "date": date, "payment": pm, "posted": posted == 1, "lines": lines,
              "total": money::format_rub(total)}),
    )
}
