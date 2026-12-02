#!/usr/bin/env python3
"""
analytics.py — Sales analytics report for Modern Kikubo.

Connects directly to PostgreSQL and generates a formatted report covering:
  • Platform overview (total orders, revenue, conversion)
  • Order status breakdown
  • Top 5 products by units sold
  • Top vendors by revenue
  • Subscription health (active vs expired)

Usage:
    pip install -r scripts/requirements.txt
    python scripts/analytics.py

Output is printed to stdout. Redirect to a file to save:
    python scripts/analytics.py > report.txt
"""

import os
import sys
from datetime import datetime

import psycopg2
from psycopg2.extras import RealDictCursor
from dotenv import load_dotenv

load_dotenv(os.path.join(os.path.dirname(__file__), "..", ".env"))

DATABASE_URL = os.getenv("DATABASE_URL")
if not DATABASE_URL:
    print("ERROR: DATABASE_URL is not set.", file=sys.stderr)
    sys.exit(1)


def ugx(amount: int | None) -> str:
    """Format an integer as UGX currency string."""
    return f"UGX {(amount or 0):>12,.0f}"


def bar(value: int, total: int, width: int = 20) -> str:
    """ASCII progress bar proportional to value/total."""
    if total == 0:
        return "░" * width
    filled = round((value / total) * width)
    return "█" * filled + "░" * (width - filled)


def run():
    conn = psycopg2.connect(DATABASE_URL)
    cur  = conn.cursor(cursor_factory=RealDictCursor)
    now  = datetime.now().strftime("%Y-%m-%d  %H:%M")

    sep = "═" * 60

    print(f"\n{sep}")
    print(f"  MODERN KIKUBO — Sales Analytics Report")
    print(f"  {now}")
    print(f"{sep}\n")

    # ── Platform overview ────────────────────────────────────────────────────
    cur.execute("""
        SELECT
            COUNT(*)                                                   AS total_orders,
            COUNT(*) FILTER (WHERE status = 'PENDING')                 AS pending,
            COUNT(*) FILTER (WHERE status = 'PAID')                    AS paid,
            COUNT(*) FILTER (WHERE status = 'PREPARING')               AS preparing,
            COUNT(*) FILTER (WHERE status = 'PICKED_UP')               AS picked_up,
            COUNT(*) FILTER (WHERE status = 'DELIVERED')               AS delivered,
            COUNT(*) FILTER (WHERE status = 'CANCELLED')               AS cancelled,
            COALESCE(SUM("totalAmount") FILTER (
                WHERE status IN ('PAID','PREPARING','PICKED_UP','DELIVERED')
            ), 0)                                                       AS revenue
        FROM "Order"
    """)
    ov = cur.fetchone()

    total = ov["total_orders"] or 1  # avoid division by zero
    print("  PLATFORM OVERVIEW")
    print(f"  {'Total orders':<20}: {ov['total_orders']}")
    print(f"  {'Total revenue':<20}: {ugx(ov['revenue'])}")
    print()

    # ── Status breakdown ─────────────────────────────────────────────────────
    print("  ORDER STATUS BREAKDOWN")
    statuses = ["pending", "paid", "preparing", "picked_up", "delivered", "cancelled"]
    for s in statuses:
        count = ov[s] or 0
        pct   = count / total * 100
        print(f"  {s.upper():<12} {bar(count, total)} {count:>4}  ({pct:4.1f}%)")
    print()

    # ── Top 5 products ───────────────────────────────────────────────────────
    cur.execute("""
        SELECT p.title,
               SUM(oi.quantity)              AS units_sold,
               SUM(oi.quantity * oi.price)   AS revenue
        FROM   "OrderItem" oi
        JOIN   "Product"   p  ON p.id = oi."productId"
        GROUP  BY p.id, p.title
        ORDER  BY units_sold DESC
        LIMIT  5
    """)
    rows = cur.fetchall()
    print("  TOP 5 PRODUCTS BY UNITS SOLD")
    if rows:
        for i, r in enumerate(rows, 1):
            print(f"  {i}. {r['title'][:36]:<36}  {r['units_sold']:>4} sold   {ugx(r['revenue'])}")
    else:
        print("  (no order items yet)")
    print()

    # ── Top vendors ──────────────────────────────────────────────────────────
    cur.execute("""
        SELECT v."shopName",
               COUNT(o.id)             AS order_count,
               COALESCE(SUM(o."totalAmount") FILTER (
                   WHERE o.status IN ('PAID','PREPARING','PICKED_UP','DELIVERED')
               ), 0)                   AS revenue
        FROM   "Vendor" v
        LEFT   JOIN "Order" o ON o."vendorId" = v.id
        GROUP  BY v.id, v."shopName"
        ORDER  BY revenue DESC
        LIMIT  5
    """)
    rows = cur.fetchall()
    print("  TOP VENDORS BY REVENUE")
    if rows:
        for i, r in enumerate(rows, 1):
            print(f"  {i}. {r['shopname'][:30]:<30}  {r['order_count']:>3} orders  {ugx(r['revenue'])}")
    else:
        print("  (no vendors yet)")
    print()

    # ── Subscription health ──────────────────────────────────────────────────
    cur.execute("""
        SELECT
            COUNT(*) FILTER (WHERE status = 'ACTIVE')   AS active,
            COUNT(*) FILTER (WHERE status = 'EXPIRED')  AS expired,
            COUNT(*) FILTER (WHERE status = 'PENDING')  AS pending,
            COALESCE(SUM(amount), 0)                     AS total_collected
        FROM "Subscription"
    """)
    sub = cur.fetchone()
    print("  SUBSCRIPTION HEALTH")
    print(f"  {'Active':<12}: {sub['active']}")
    print(f"  {'Expired':<12}: {sub['expired']}")
    print(f"  {'Pending':<12}: {sub['pending']}")
    print(f"  {'Collected':<12}: {ugx(sub['total_collected'])}")

    print(f"\n{sep}\n")

    cur.close()
    conn.close()


if __name__ == "__main__":
    run()
