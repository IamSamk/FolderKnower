-- 003: support, audit, analytics, views, triggers, procedures

CREATE TABLE tickets (
  id BIGSERIAL PRIMARY KEY,
  user_id BIGINT NOT NULL REFERENCES users(id),
  order_id BIGINT REFERENCES orders(id) ON DELETE SET NULL,
  subject TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'open',
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE ticket_messages (
  id BIGSERIAL PRIMARY KEY,
  ticket_id BIGINT NOT NULL REFERENCES tickets(id) ON DELETE CASCADE,
  author_id BIGINT NOT NULL REFERENCES users(id),
  body TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE audit_log (
  id BIGSERIAL PRIMARY KEY,
  table_name TEXT NOT NULL,
  row_id BIGINT,
  action TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE page_views (
  id BIGSERIAL PRIMARY KEY,
  user_id BIGINT REFERENCES users(id) ON DELETE SET NULL,
  product_id BIGINT REFERENCES products(id) ON DELETE SET NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE daily_sales (
  day DATE PRIMARY KEY,
  orders_count INT NOT NULL,
  revenue NUMERIC(14, 2) NOT NULL
);


CREATE VIEW order_totals AS
  SELECT o.id AS order_id, o.user_id, SUM(i.quantity * i.unit_price) AS items_total
  FROM orders o JOIN order_items i ON i.order_id = o.id
  GROUP BY o.id, o.user_id;

CREATE MATERIALIZED VIEW top_products AS
  SELECT p.id, p.title, COUNT(i.id) AS sold
  FROM products p JOIN order_items i ON i.product_id = p.id
  GROUP BY p.id, p.title;

CREATE VIEW open_tickets AS
  SELECT t.id, t.subject, u.email FROM tickets t JOIN users u ON u.id = t.user_id WHERE t.status = 'open';

CREATE FUNCTION audit_row() RETURNS trigger AS $$
BEGIN
  INSERT INTO audit_log (table_name, row_id, action) VALUES (TG_TABLE_NAME, NEW.id, TG_OP);
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE FUNCTION reserve_stock() RETURNS trigger AS $$
BEGIN
  UPDATE inventory SET quantity = quantity - NEW.quantity WHERE product_id = NEW.product_id;
  IF NOT FOUND THEN
    RAISE EXCEPTION 'no stock for product %', NEW.product_id;
  END IF;
  INSERT INTO inventory_moves (inventory_id, delta)
    SELECT id, -NEW.quantity FROM inventory WHERE product_id = NEW.product_id;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE FUNCTION touch_order_total() RETURNS trigger AS $$
BEGIN
  UPDATE orders SET total = (SELECT items_total FROM order_totals WHERE order_id = NEW.order_id)
  WHERE id = NEW.order_id;
  RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER orders_audit AFTER INSERT OR UPDATE ON orders FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER payments_audit AFTER INSERT ON payments FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER items_reserve BEFORE INSERT ON order_items FOR EACH ROW EXECUTE FUNCTION reserve_stock();
CREATE TRIGGER items_total AFTER INSERT OR UPDATE OR DELETE ON order_items FOR EACH ROW EXECUTE FUNCTION touch_order_total();

CREATE PROCEDURE roll_up_daily_sales(d DATE) LANGUAGE sql AS $$
  INSERT INTO daily_sales (day, orders_count, revenue)
    SELECT d, COUNT(*), SUM(total) FROM orders WHERE created_at::date = d;
$$;

CREATE PROCEDURE purge_old_sessions() LANGUAGE sql AS $$
  DELETE FROM sessions WHERE expires_at < now();
$$;
