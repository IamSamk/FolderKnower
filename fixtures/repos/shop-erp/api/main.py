from fastapi import FastAPI
import psycopg

app = FastAPI()
db = psycopg.connect("postgresql://shop")


@app.get("/orders/{order_id}")
def get_order(order_id: int):
    return db.execute("SELECT * FROM orders WHERE id = %s", (order_id,)).fetchone()
