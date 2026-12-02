#!/usr/bin/env python3
"""
seed_db.py — Populate the database with demo data for development and grading.

Creates:
  - 1 admin, 1 vendor, 1 buyer, 1 boda rider (all with hashed passwords)
  - 1 vendor profile + active monthly subscription
  - 4 products (one per category)
  - 1 boda rider record

Usage:
    pip install -r scripts/requirements.txt
    python scripts/seed_db.py

The script is idempotent — running it twice will not create duplicates
because every INSERT uses ON CONFLICT DO NOTHING.
"""

import os
import sys
import bcrypt
import psycopg2
from psycopg2.extras import execute_values
from dotenv import load_dotenv

# Load .env from the project root (one level up from scripts/).
load_dotenv(os.path.join(os.path.dirname(__file__), "..", ".env"))

DATABASE_URL = os.getenv("DATABASE_URL")
if not DATABASE_URL:
    print("ERROR: DATABASE_URL is not set. Add it to your .env file.", file=sys.stderr)
    sys.exit(1)


def hash_password(plain: str) -> str:
    """Hash a plaintext password using bcrypt (cost factor 10)."""
    return bcrypt.hashpw(plain.encode("utf-8"), bcrypt.gensalt(10)).decode("utf-8")


def seed():
    conn = psycopg2.connect(DATABASE_URL)
    cur  = conn.cursor()

    # ── Users ────────────────────────────────────────────────────────────────
    print("→ Seeding users…")
    users = [
        ("admin-seed-001",  "Rebecca Admin",   "admin@modernkikubo.com",  "+256700000001", hash_password("Admin@123"),  "ADMIN"),
        ("vendor-seed-001", "Grace Namukasa",  "grace@modernkikubo.com",  "+256700000002", hash_password("Vendor@123"), "VENDOR"),
        ("buyer-seed-001",  "John Ssekandi",   "john@modernkikubo.com",   "+256700000003", hash_password("Buyer@123"),  "BUYER"),
        ("boda-seed-001",   "Moses Mukasa",    "moses@modernkikubo.com",  "+256700000004", hash_password("Boda@123"),   "BODA"),
    ]
    execute_values(cur, """
        INSERT INTO "User" (id, name, email, phone, password, role)
        VALUES %s
        ON CONFLICT (email) DO NOTHING
    """, users)
    print(f"   {len(users)} users (skipped if already exist)")

    # ── Vendor profile ───────────────────────────────────────────────────────
    print("→ Seeding vendor profile…")
    cur.execute("""
        INSERT INTO "Vendor" (id, "userId", "shopName", location, description, "isActive")
        VALUES (%s, %s, %s, %s, %s, %s)
        ON CONFLICT ("userId") DO NOTHING
    """, ("v-seed-001", "vendor-seed-001",
          "Grace Fashion Hub",
          "Kampala, Owino Market",
          "Quality clothing — new and second-hand", True))

    # ── Active subscription ──────────────────────────────────────────────────
    print("→ Seeding vendor subscription…")
    cur.execute("""
        INSERT INTO "Subscription" (id, "vendorId", plan, amount, "expiresAt", status)
        VALUES (%s, %s, %s, %s, NOW() + INTERVAL '30 days', 'ACTIVE'::"SubStatus")
        ON CONFLICT (id) DO NOTHING
    """, ("sub-seed-001", "v-seed-001", "MONTHLY", 15000))

    # ── Products ─────────────────────────────────────────────────────────────
    print("→ Seeding products…")
    # (id, vendorId, title, description, price, category, size, condition, photos)
    products = [
        (
            "p-seed-001", "v-seed-001",
            "Women's Floral Dress", "Lightweight floral summer dress, perfect for Kampala weather.",
            45000, "WOMEN", "M", "NEW",
            ["https://res.cloudinary.com/demo/image/upload/w_400/sample.jpg"],
        ),
        (
            "p-seed-002", "v-seed-001",
            "Men's Oxford Shirt", "Smart-casual Oxford shirt in white.",
            35000, "MEN", "L", "LIKE_NEW",
            ["https://res.cloudinary.com/demo/image/upload/w_400/sample.jpg"],
        ),
        (
            "p-seed-003", "v-seed-001",
            "Children's School Backpack", "Durable backpack with water bottle pocket.",
            28000, "CHILDREN", None, "GOOD",
            ["https://res.cloudinary.com/demo/image/upload/w_400/sample.jpg"],
        ),
        (
            "p-seed-004", "v-seed-001",
            "Nike Running Shoes", "Comfortable running shoes, lightly used.",
            85000, "SPORTS", "42", "LIKE_NEW",
            ["https://res.cloudinary.com/demo/image/upload/w_400/sample.jpg"],
        ),
    ]
    for pid, vid, title, desc, price, cat, size, cond, photos in products:
        cur.execute("""
            INSERT INTO "Product" (id, "vendorId", title, description, price,
                                   category, size, condition, photos)
            VALUES (%s, %s, %s, %s, %s,
                    %s::"Category", %s, %s::"Condition", %s)
            ON CONFLICT (id) DO NOTHING
        """, (pid, vid, title, desc, price, cat, size, cond, photos))
    print(f"   {len(products)} products (skipped if already exist)")

    # ── Boda rider ───────────────────────────────────────────────────────────
    print("→ Seeding boda rider…")
    cur.execute("""
        INSERT INTO "Boda" (id, "userId", "plateNo", "isActive")
        VALUES (%s, %s, %s, %s)
        ON CONFLICT ("userId") DO NOTHING
    """, ("boda-r-seed-001", "boda-seed-001", "UAW 123K", True))

    conn.commit()
    cur.close()
    conn.close()

    print("\n✓ Seed complete.")
    print("  Login credentials:")
    print("  admin@modernkikubo.com  / Admin@123")
    print("  grace@modernkikubo.com  / Vendor@123")
    print("  john@modernkikubo.com   / Buyer@123")
    print("  moses@modernkikubo.com  / Boda@123")


if __name__ == "__main__":
    seed()
