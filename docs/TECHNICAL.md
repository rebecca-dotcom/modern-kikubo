# Modern Kikubo — Technical Documentation

Modern Kikubo is a multi-vendor marketplace for second-hand clothes in Uganda. Vendors list items, buyers browse and order, and boda riders handle last-mile delivery.

---

## Live URLs

| Service | URL |
|---|---|
| Marketplace | https://modern-kikubo.vercel.app |
| API | https://modern-kikubo.onrender.com |
| Admin Panel | https://modern-kikubo-admin.onrender.com |

---

## Architecture

```
Browser (React SPA — Vercel)
        │  HTTP/JSON
        ▼
Rust REST API — Actix-web 4 (Render, Docker)
        │
        ├── JWT middleware       — verifies token on protected routes
        ├── Role middleware      — guards routes by user role
        ├── Cloudinary           — product image uploads
        ├── Pesapal              — mobile money payments (MTN MoMo / Airtel)
        ├── Lettre (SMTP)        — email notifications via Gmail
        │
        ├── Routes
        │   ├── /api/auth        — register, login, me
        │   ├── /api/products    — CRUD for listings
        │   ├── /api/vendors     — shop registration and management
        │   ├── /api/orders      — order placement and status updates
        │   ├── /api/delivery    — boda rider assignment and tracking
        │   ├── /api/subscriptions — vendor payment plans
        │   └── /api/admin       — platform statistics and management
        │
        └── SQLx (raw SQL)
                │
                └── PostgreSQL 15 (Render)

Python Admin — FastAPI + Jinja2 (Render)
        │
        └── Calls Rust API internally for all data
```

---

## Tech Stack

| Layer | Technology |
|---|---|
| Frontend | React 19, Vite, React Router 7 |
| Backend | Rust, Actix-web 4, SQLx |
| Admin | Python 3, FastAPI, Jinja2 |
| Database | PostgreSQL 15 |
| Auth | JWT (HS256), bcrypt |
| Images | Cloudinary |
| Payments | Pesapal (MTN MoMo, Airtel Money) |
| Email | Lettre + Gmail SMTP |
| Frontend host | Vercel |
| API + Admin host | Render |

---

## Authentication

- **Register** `POST /api/auth/register` — hashes password with bcrypt, creates user with default role `BUYER`
- **Login** `POST /api/auth/login` — verifies password, returns a signed JWT (7-day expiry)
- **Protected routes** — client sends `Authorization: Bearer <token>` on every request; middleware decodes and attaches the user
- **Role guards** — each route checks the user's role; a mismatch returns `403 Forbidden`

---

## Roles

| Role | What they can do |
|---|---|
| `ADMIN` | Full access — view all users, vendors, orders, riders, subscriptions, reports |
| `VENDOR` | Manage own shop, listings, orders; pay subscription |
| `BUYER` | Browse products, place orders, track order history |
| `BODA` | View assigned deliveries, mark picked up / delivered |

Roles are set at registration. Admin accounts are created by calling the register endpoint with `"role": "ADMIN"` in the request body.

---

## Image Uploads

Product photos go through Cloudinary:

1. Vendor submits the image via multipart form
2. Rust API streams it directly to Cloudinary (no temporary file on disk)
3. Cloudinary returns a secure URL stored in the `products` table

---

## Vendor Subscriptions

A vendor's shop is hidden to buyers until they hold an active subscription.

| Plan | Price (UGX) | Duration |
|---|---|---|
| Monthly | 15,000 | 30 days |
| Quarterly | 145,000 | 90 days |
| Yearly | 180,000 | 365 days |

**Payment flow:**
1. Vendor selects a plan and enters their MTN or Airtel number
2. API calls Pesapal to initiate a MoMo prompt
3. Vendor approves on their phone
4. Pesapal webhook confirms payment → subscription record created → shop goes live

---

## Order Lifecycle

```
PENDING → PAID → PREPARING → PICKED_UP → DELIVERED
                                   │
                             CANCELLED (any stage, by admin)
```

| Status | Set by |
|---|---|
| PENDING | Created automatically on order placement |
| PAID | Confirmed after MoMo payment |
| PREPARING | Vendor (once packaging begins) |
| PICKED_UP | Boda rider |
| DELIVERED | Boda rider |
| CANCELLED | Admin |

---

## Email Notifications

Sent via Gmail SMTP using the `lettre` library in Rust.

| Trigger | Recipient |
|---|---|
| Buyer places an order | Vendor — order summary with items, total, delivery address |
| Boda marks PICKED_UP | Buyer — "Your order is on the way" |
| Boda marks DELIVERED | Buyer — "Your order has been delivered" |

If `GMAIL_USER` or `GMAIL_APP_PASS` are not set, emails are silently skipped — the app continues to work normally.

---

## Admin Panel

The admin panel is a separate Python/FastAPI service at `https://modern-kikubo-admin.onrender.com`. It has its own login and calls the Rust API internally using an admin JWT.

**Sections:** Overview, Users, Vendors, Products, Orders, Boda Riders, Subscriptions, Payments, Reports, Activity

---

## Environment Variables

### Rust API (Render)

| Variable | Purpose |
|---|---|
| `DATABASE_URL` | PostgreSQL connection string |
| `JWT_SECRET` | Secret for signing JWTs |
| `CLIENT_URL` | Frontend URL for CORS (https://modern-kikubo.vercel.app) |
| `CLOUDINARY_CLOUD_NAME` | Cloudinary account name |
| `CLOUDINARY_API_KEY` | Cloudinary API key |
| `CLOUDINARY_API_SECRET` | Cloudinary API secret |
| `CLOUDINARY_UPLOAD_PRESET` | Cloudinary upload preset |
| `PESAPAL_CONSUMER_KEY` | Pesapal API key |
| `PESAPAL_CONSUMER_SECRET` | Pesapal API secret |
| `GMAIL_USER` | Gmail address for sending emails |
| `GMAIL_APP_PASS` | Gmail app password |
| `PORT` | Server port (set to 5000) |

### Python Admin (Render)

| Variable | Purpose |
|---|---|
| `RUST_API_URL` | Internal API base URL (https://modern-kikubo.onrender.com/api) |
| `SESSION_SECRET` | Secret for session cookies |

### React Frontend (Vercel)

| Variable | Purpose |
|---|---|
| `VITE_API_URL` | API base URL (https://modern-kikubo.onrender.com/api) |
| `VITE_ADMIN_URL` | Admin panel URL (https://modern-kikubo-admin.onrender.com) |

---

## Local Development

```bash
# Rust API
cd rust-backend
cp .env.example .env   # fill in your values
cargo run

# React frontend
cd client
npm install
npm run dev

# Python admin
cd admin-py
pip install -r requirements.txt
uvicorn main:app --reload --port 8080
```

The frontend runs on `http://localhost:5173`, the API on `http://localhost:5000`, and the admin on `http://localhost:8080`.
