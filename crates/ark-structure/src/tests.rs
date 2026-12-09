use super::*;
use ark_link::{LinkInputs, ParsedFile, link};
use ark_scan::{Language, ScannedFile};

fn pf(path: &str, src: &str) -> ParsedFile {
    let lang = Language::from_path(path).unwrap();
    ParsedFile {
        scan: ScannedFile {
            path: path.to_owned(),
            size: src.len() as u64,
            hash: format!("{:x}", src.len()),
            language: Some(lang),
            other: None,
        },
        facts: ark_parse::parse_file(lang, path, src),
    }
}

fn fixture() -> Vec<ParsedFile> {
    let mut v = vec![
        // UI lives in a folder called "shared" - the folder name must not win.
        pf(
            "shared/TodoList.tsx",
            r#"import React from "react";
import { addTodo } from "../client/api";
export function TodoList() { return <button onClick={() => addTodo("x")}>Add</button>; }"#,
        ),
        pf(
            "client/api.ts",
            r#"export async function addTodo(t: string) { return fetch("/api/todos", { method: "POST" }); }"#,
        ),
        pf(
            "client/format.ts",
            r#"import { addTodo } from "./api";
export function fmt(s: string) { return s.trim(); }"#,
        ),
        // Backend hidden in a folder called "web".
        pf(
            "web/routes.py",
            r#"from fastapi import APIRouter
from .models import Todo
from .schemas import TodoCreate
router = APIRouter()
@router.post("/todos")
def create(body: TodoCreate, db):
    db.add(Todo(title=body.title))
    db.commit()
"#,
        ),
        pf(
            "web/models.py",
            r#"from sqlalchemy import Column, Integer, String, ForeignKey
from sqlalchemy.orm import relationship
from .db import Base
class User(Base):
    __tablename__ = "users"
    id = Column(Integer, primary_key=True)
    todos = relationship("Todo")
class Todo(Base):
    __tablename__ = "todos"
    id = Column(Integer, primary_key=True)
    title = Column(String, nullable=False)
    owner_id = Column(Integer, ForeignKey("users.id"))
"#,
        ),
        pf(
            "web/schemas.py",
            "from pydantic import BaseModel\nclass TodoCreate(BaseModel):\n    title: str\n    owner_id: int\n",
        ),
        pf(
            "jobs/emails.py",
            "from celery import Celery\napp = Celery()\n@app.task\ndef send_digest(user_id):\n    pass\n",
        ),
    ];
    v.sort_by(|a, b| a.scan.path.cmp(&b.scan.path));
    v
}

#[test]
fn tiers_are_semantic_not_folder_based() {
    let files = fixture();
    let linked = link(&files, &LinkInputs::default());
    let s = build(&StructureInput {
        files: &files,
        linked: &linked,
        schema_sources: &[],
        overrides: &BTreeMap::new(),
    });
    let t = |p: &str| s.file_tiers[p].tier;
    assert_eq!(t("shared/TodoList.tsx"), TierLabel::Frontend);
    assert_eq!(t("client/api.ts"), TierLabel::Frontend);
    assert_eq!(
        t("client/format.ts"),
        TierLabel::Frontend,
        "propagated from import neighbour"
    );
    assert_eq!(t("web/routes.py"), TierLabel::Backend);
    assert_eq!(t("web/models.py"), TierLabel::Storage);
    assert_eq!(t("jobs/emails.py"), TierLabel::Workers);
    assert_eq!(s.summary.kind, ProjectKind::FullStack);
    assert!(
        s.summary.headline.contains("FastAPI"),
        "{}",
        s.summary.headline
    );
    assert_eq!(
        s.file_tiers["web/routes.py"].role.as_deref(),
        Some("route-handler")
    );
}

#[test]
fn er_models_relations_mirrors_and_db_edges() {
    let files = fixture();
    let linked = link(&files, &LinkInputs::default());
    let s = build(&StructureInput {
        files: &files,
        linked: &linked,
        schema_sources: &[(
            "db/schema.sql".to_owned(),
            "CREATE TABLE tags (id SERIAL PRIMARY KEY, todo_id INT NOT NULL REFERENCES todos(id));"
                .to_owned(),
        )],
        overrides: &BTreeMap::new(),
    });
    let todo = s.data_models.iter().find(|m| m.name == "Todo").unwrap();
    assert_eq!(todo.table.as_deref(), Some("todos"));
    assert_eq!(todo.relations[0].target, "model:web/models.py#User");
    assert_eq!(todo.relations[0].kind, ark_schema::RelationKind::ManyToOne);
    assert!(todo.fields.iter().any(|f| f.name == "id" && f.primary_key));
    assert!(
        todo.mirrors
            .contains(&"model:web/schemas.py#TodoCreate".to_owned())
    );
    let tags = s.data_models.iter().find(|m| m.name == "tags").unwrap();
    assert_eq!(tags.relations[0].target, "model:web/models.py#Todo");
    assert!(
        s.db_edges.iter().any(
            |e| e.source == "fn:web/routes.py#create" && e.target == "model:web/models.py#Todo"
        )
    );
}

#[test]
fn overrides_and_determinism() {
    let files = fixture();
    let linked = link(&files, &LinkInputs::default());
    let mut ov = BTreeMap::new();
    ov.insert("jobs/".to_owned(), TierLabel::Backend);
    let a = build(&StructureInput {
        files: &files,
        linked: &linked,
        schema_sources: &[],
        overrides: &ov,
    });
    assert_eq!(a.file_tiers["jobs/emails.py"].tier, TierLabel::Backend);
    assert_eq!(a.file_tiers["jobs/emails.py"].confidence, 1.0);
    let b = build(&StructureInput {
        files: &files,
        linked: &linked,
        schema_sources: &[],
        overrides: &ov,
    });
    assert_eq!(format!("{:?}", a.tiers), format!("{:?}", b.tiers));
}

#[test]
fn proto_messages_become_schema_models() {
    let src = "syntax = \"proto3\";\nmessage Money {\n  string currency_code = 1;\n  int64 units = 2;\n}\nmessage CartItem {\n  string product_id = 1;\n  repeated Money prices = 2;\n  message Inner { int32 x = 1; }\n  optional string note = 3;\n}\n";
    let m = crate::models::proto_models("pb/demo.proto", src);
    assert_eq!(m.len(), 3);
    let cart = &m.iter().find(|(d, _)| d.name == "CartItem").unwrap().0;
    assert_eq!(cart.fields.len(), 2);
    assert!(cart.fields.iter().any(|f| f.name == "note" && f.nullable));
    let rels = &m.iter().find(|(d, _)| d.name == "CartItem").unwrap().1;
    assert_eq!(rels[0].0, "Money");
}

const PG_SQL: &str = r#"
-- core tables
CREATE TABLE customers (
  id SERIAL PRIMARY KEY,
  email VARCHAR(255) NOT NULL UNIQUE,
  name TEXT
);
CREATE TABLE orders (
  id SERIAL PRIMARY KEY,
  customer_id INT NOT NULL REFERENCES customers(id) ON DELETE CASCADE,
  total NUMERIC(10, 2) NOT NULL,
  note TEXT
) ENGINE=InnoDB;
CREATE TABLE audit_log (id SERIAL PRIMARY KEY, table_name TEXT, row_id INT, at TIMESTAMP);
CREATE TABLE profiles (id INT PRIMARY KEY, customer_id INT UNIQUE, bio TEXT);
ALTER TABLE profiles ADD CONSTRAINT fk_prof FOREIGN KEY (customer_id) REFERENCES customers (id) ON DELETE SET NULL;
ALTER TABLE orders ADD COLUMN coupon_id INT;
CREATE TABLE coupons (code TEXT PRIMARY KEY);
ALTER TABLE orders ADD FOREIGN KEY (coupon_id) REFERENCES coupons(code);

CREATE VIEW big_orders AS
  SELECT o.id, c.email AS buyer, o.total FROM orders o JOIN customers c ON c.id = o.customer_id WHERE o.total > 100;

CREATE OR REPLACE FUNCTION log_order() RETURNS trigger AS $$
BEGIN
  IF NEW.total < 0 THEN
    RAISE EXCEPTION 'negative total';
  END IF;
  INSERT INTO audit_log (table_name, row_id, at) VALUES ('orders', NEW.id, now());
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER orders_audit AFTER INSERT OR UPDATE ON orders
  FOR EACH ROW WHEN (NEW.total IS NOT NULL) EXECUTE FUNCTION log_order();

CREATE PROCEDURE close_month(m INT) LANGUAGE sql AS $$
  DELETE FROM audit_log WHERE at < now();
  UPDATE orders SET note = 'closed' WHERE id IN (SELECT id FROM big_orders);
$$;
"#;

#[test]
fn sql_tables_alter_views_triggers() {
    let mut raw = Vec::new();
    crate::models::sql_apply(&mut raw, "db/001.sql", PG_SQL);
    let models = crate::models::finalize(raw);
    let get = |n: &str| models.iter().find(|m| m.name == n).unwrap();
    let orders = get("orders");
    assert!(
        orders
            .fields
            .iter()
            .any(|f| f.name == "total" && f.ty.as_deref() == Some("NUMERIC(10, 2)"))
    );
    let cust = orders
        .fields
        .iter()
        .find(|f| f.name == "customer_id")
        .unwrap();
    assert_eq!(cust.on_delete.as_deref(), Some("cascade"));
    assert!(!cust.nullable);
    // ALTER ... ADD FOREIGN KEY
    assert!(
        orders
            .fields
            .iter()
            .any(|f| f.name == "coupon_id" && f.references.as_deref() == Some("coupons.code"))
    );
    assert_eq!(orders.relations.len(), 2);
    // unique FK -> one to one
    let prof = get("profiles");
    assert_eq!(prof.relations[0].kind, ark_schema::RelationKind::OneToOne);
    assert!(
        get("customers")
            .fields
            .iter()
            .any(|f| f.name == "email" && f.unique)
    );

    let objs = crate::dbobjects::extract(&[("db/001.sql".into(), PG_SQL.into())], &models);
    let by = |n: &str| objs.iter().find(|o| o.name == n).unwrap();
    let view = by("big_orders");
    assert_eq!(view.columns, vec!["id", "buyer", "total"]);
    assert_eq!(view.reads.len(), 2);
    let trig = by("orders_audit");
    assert_eq!(trig.timing.as_deref(), Some("AFTER"));
    assert_eq!(trig.events, vec!["INSERT", "UPDATE"]);
    assert_eq!(trig.level.as_deref(), Some("ROW"));
    assert!(trig.on.as_deref().unwrap().ends_with("#orders"));
    assert!(trig.runs.is_some());
    assert!(trig.writes.iter().any(|w| w.ends_with("#audit_log")));
    assert!(trig.can_reject);
    assert!(trig.summary.contains("audit_log"), "{}", trig.summary);
    let f = by("log_order");
    assert!(
        f.summary.contains("Fired by trigger `orders_audit`"),
        "{}",
        f.summary
    );
    let p = by("close_month");
    assert_eq!(p.kind, ark_schema::DbObjectKind::Procedure);
    assert!(p.writes.len() == 2 && !p.reads.is_empty(), "{p:?}");
}

#[test]
fn mysql_and_sqlite_trigger_bodies() {
    let src = "DELIMITER $$\nCREATE TRIGGER bi BEFORE INSERT ON a FOR EACH ROW\nBEGIN\n  SET NEW.x = 1;\n  INSERT INTO b (v) VALUES (NEW.id);\nEND$$\nDELIMITER ;\nCREATE TABLE a (id INT PRIMARY KEY, x INT);\nCREATE TABLE b (v INT);\nCREATE TRIGGER lite AFTER DELETE ON a BEGIN DELETE FROM b WHERE v = OLD.id; END;\n";
    let mut raw = Vec::new();
    crate::models::sql_apply(&mut raw, "m.sql", src);
    let models = crate::models::finalize(raw);
    let objs = crate::dbobjects::extract(&[("m.sql".into(), src.into())], &models);
    assert_eq!(objs.len(), 2, "{objs:?}");
    let bi = objs.iter().find(|o| o.name == "bi").unwrap();
    assert_eq!(bi.timing.as_deref(), Some("BEFORE"));
    assert!(bi.writes.iter().any(|w| w.ends_with("#b")));
    let lite = objs.iter().find(|o| o.name == "lite").unwrap();
    assert_eq!(lite.events, vec!["DELETE"]);
    assert!(lite.writes.iter().any(|w| w.ends_with("#b")));
}

#[test]
fn drop_table_and_drizzle() {
    let mut raw = Vec::new();
    crate::models::sql_apply(
        &mut raw,
        "1.sql",
        "CREATE TABLE gone (id INT);\nCREATE TABLE kept (id INT);\n",
    );
    crate::models::sql_apply(&mut raw, "2.sql", "DROP TABLE IF EXISTS gone;\n");
    assert_eq!(raw.len(), 1);
    let ts = "export const users = pgTable(\"users\", {\n  id: serial(\"id\").primaryKey(),\n  email: varchar(\"email\", { length: 255 }).notNull().unique(),\n});\nexport const posts = pgTable('posts', {\n  id: serial('id').primaryKey(),\n  authorId: integer('author_id').notNull().references(() => users.id, { onDelete: 'cascade' }),\n  bio: text('bio'),\n});\n";
    let m = crate::models::finalize(crate::models::drizzle_models("db/schema.ts", ts));
    assert_eq!(m.len(), 2);
    let posts = m.iter().find(|x| x.name == "posts").unwrap();
    assert_eq!(posts.relations.len(), 1);
    assert_eq!(posts.fields[1].on_delete.as_deref(), Some("cascade"));
    assert!(posts.fields.iter().any(|f| f.name == "bio" && f.nullable));
}

#[test]
fn orm_hooks_become_triggers() {
    let files = fixture();
    let linked = link(&files, &LinkInputs::default());
    let s = build(&StructureInput {
        files: &files,
        linked: &linked,
        schema_sources: &[],
        overrides: &BTreeMap::new(),
    });
    let src = r#"
@receiver(post_save, sender=Todo)
def audit_todo(sender, instance, **kw):
    User.objects.create(name="x")

@receiver([pre_delete], sender=Todo)
def guard(sender, instance, **kw):
    raise PermissionError("no")

def tidy(sender, **kw):
    pass
post_delete.connect(tidy, sender=Todo)

@event.listens_for(Todo, "before_update")
def stamp(mapper, conn, target):
    target.touched = True
"#;
    let hooks = ormhooks::extract("web/signals.py", src, &s.data_models);
    let by = |n: &str| hooks.iter().find(|h| h.name == n).unwrap();
    let a = by("audit_todo");
    assert_eq!(a.timing.as_deref(), Some("AFTER"));
    assert_eq!(a.events, ["INSERT", "UPDATE"]);
    assert_eq!(a.source.as_deref(), Some("django"));
    assert_eq!(a.writes, ["model:web/models.py#User"]);
    assert!(!a.can_reject);
    assert!(by("guard").can_reject);
    assert_eq!(by("tidy").events, ["DELETE"]);
    assert_eq!(by("stamp").source.as_deref(), Some("sqlalchemy"));
    assert_eq!(by("stamp").timing.as_deref(), Some("BEFORE"));
    assert!(
        a.summary
            .starts_with("Django signal fires after `todos` rows")
    );
    assert_eq!(
        a.on.as_deref(),
        Some(
            s.data_models
                .iter()
                .find(|m| m.name == "Todo")
                .unwrap()
                .id
                .as_str()
        )
    );
}
