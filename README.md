# Modern Kikubo 🛍️

**A multi-vendor second-hand clothes marketplace built for Uganda.**

Modern Kikubo connects buyers, vendors, and boda riders in a single platform. Vendors list second-hand clothes from physical markets like Owino; buyers browse and pay via Mobile Money (MTN MoMo / Airtel Money); boda riders handle last-mile delivery.

---

## Wireframes

Interactive low-fidelity wireframes covering all five key screens:

| Screen | Description |
|---|---|
| **Home Page** | Hero, category grid, featured product cards, navbar search |
| **Product Detail** | Photo gallery, product metadata, MoMo payment modal |
| **Vendor Dashboard** | Stats tiles, listings table, subscription alert |
| **Admin Dashboard** | Orders bar chart, subscriptions list, platform stats |
| **Buyer Orders** | Category filter, product grid, order history with status pills |

🔗 **[View Wireframes →](https://claude.ai/artifact/ADgrLByueTQU9uPF5p1WtT)**

> Source file: [`docs/wireframes.html`](docs/wireframes.html)

---

## Features

| Feature | Description |
|---|---|
| **Role-based authentication** | Four roles: Admin, Vendor, Buyer, Boda Rider — each with its own dashboard |
| **Product listings** | Vendors upload clothes with photos (Cloudinary), price, size, condition and category |
| **Mobile Money payment** | MTN MoMo & Airtel Money checkout via Pesapal API |
| **Vendor subscriptions** | Monthly / Quarterly / Yearly plans paid via MoMo to activate a vendor shop |
| **Boda delivery tracking** | Admin assigns a rider to a paid order; rider updates status (Picked Up → Delivered) |
| **Email notifications** | Buyer emailed on order confirmation and payment confirmation; vendor emailed on every new order |
| **Search & browse** | Search across all categories or filter within Women / Men / Children / Sports |
| **Admin dashboard** | Manage vendors, orders, riders, and subscriptions with an SVG bar chart overview |
| **Real-time backend** | WebSocket endpoint for live order status updates (actix-ws) |

---

## Tech Stack

### Frontend
- **React 19** + Vite 8
- React Router v7 (client-side routing)
- Axios (API calls)
- CSS Modules (no UI library — all custom)

### Backend
- **Rust** + Actix-web 4 (async HTTP framework)
- **SQLx 0.7** — compile-time-verified PostgreSQL queries
- **bcrypt 0.15** — password hashing
- **jsonwebtoken 9** — JWT authentication (HS256)
- **actix-ws** — WebSocket real-time backend
- **reqwest** — outbound HTTP (Pesapal, Cloudinary)
- **tracing + tracing-actix-web** — structured JSON logging

### Database
- **PostgreSQL 15** + Prisma ORM (schema / migrations)

### Python Utilities
- **psycopg2** — database seeding and analytics scripts
- **pytest + requests** — API integration tests
- **scripts/seed_db.py** — seed users, vendors, products, subscriptions
- **scripts/analytics.py** — sales report with ASCII charts
- **scripts/health_check.py** — smoke-test every endpoint after deploy

### Services
- **Cloudinary** — product photo storage
- **Gmail** via lettre 0.11 (Rust SMTP crate, in the backend) — transactional email
- **Pesapal** — MoMo payment processing
- **Render** — backend deployment (Docker)

---

## Project Structure

```
modern-kikubo/
├── client/                      # React frontend (Vite)
│   └── src/
│       ├── api/                 # Axios instance
│       ├── components/          # Navbar, DashboardLayout, ProductCard
│       ├── context/             # AuthContext (JWT + user state)
│       └── pages/               # Home, Category, ProductDetail, dashboards
├── rust-backend/                # Rust / Actix-web REST API
│   ├── src/
│   │   ├── main.rs              # Server entry point
│   │   ├── config.rs            # Settings from environment variables
│   │   ├── errors.rs            # Centralised AppError → HTTP responses
│   │   ├── middleware/          # JWT extractor (FromRequest)
│   │   ├── models/              # Serde structs (User, Product, Order, …)
│   │   └── routes/              # auth, products, orders, vendors, admin,
│   │                            # subscriptions, payments, delivery, ws
│   ├── Cargo.toml
│   └── Dockerfile               # Multi-stage build (rust:slim → debian:slim)
├── scripts/                     # Python utilities
│   ├── seed_db.py               # Seed demo data
│   ├── analytics.py             # Sales analytics report
│   ├── health_check.py          # Post-deploy smoke test
│   └── requirements.txt
├── tests/
│   └── test_api.py              # pytest integration tests (14 tests)
├── prisma/
│   ├── schema.prisma            # Data models
│   └── migrations/              # Migration history
└── .env                         # Environment variables (never committed)
```

---

## Data Models

```
User        — id, name, email, phone, password, role
Vendor      — shopName, location, description, isActive
Product     — title, description, price, category, size, condition, photos[]
Order       — buyer, vendor, boda, status, totalAmount, deliveryAddress, items[]
OrderItem   — product, quantity, price
Subscription— vendor, plan, amount, expiresAt, status
Payment     — order, amount, method, status, reference
Boda        — plateNo, isActive
```

---

## User Roles

| Role | Access |
|---|---|
| **ADMIN** | Full platform management — vendors, orders, riders, subscriptions |
| **VENDOR** | Register a shop, upload listings, view orders, subscribe to activate |
| **BUYER** | Browse, search, buy, track orders |
| **BODA** | View assigned deliveries, mark picked up / delivered |

---

## Getting Started

### Prerequisites
- [Rust](https://rustup.rs/) 1.78+
- PostgreSQL 15
- Python 3.11+ (for utility scripts)
- A [Cloudinary](https://cloudinary.com) account (free tier works)

### 1. Clone the repository
```bash
git clone https://github.com/rebecca-dotcom/modern-kikubo.git
cd modern-kikubo
```

### 2. Set up environment variables
```bash
cp rust-backend/.env.example .env
```
Edit `.env` and fill in your values.

### 3. Set up the database
```bash
npx prisma migrate dev
npx prisma generate
```

### 4. Seed demo data (optional)
```bash
pip install -r scripts/requirements.txt
python scripts/seed_db.py
```

### 5. Run the Rust backend
```bash
cd rust-backend
cargo run
# Server starts on http://localhost:5000
```

### 6. Run the React frontend
```bash
cd client && npm install && npm run dev
# Frontend starts on http://localhost:5173
```

---

## API Endpoints

| Method | Endpoint | Auth | Description |
|---|---|---|---|
| GET | `/api/health` | — | Health check |
| POST | `/api/auth/register` | — | Register a new user |
| POST | `/api/auth/login` | — | Login, returns JWT |
| GET | `/api/auth/me` | JWT | Current user profile |
| GET | `/api/products` | — | List products (`?search=&category=&min_price=&max_price=`) |
| GET | `/api/products/:id` | — | Single product detail |
| POST | `/api/products` | VENDOR | Create a listing |
| PATCH | `/api/products/:id` | VENDOR/ADMIN | Edit a listing |
| DELETE | `/api/products/:id` | VENDOR/ADMIN | Delete a listing |
| POST | `/api/vendors/register` | VENDOR | Create a shop |
| GET | `/api/vendors/me` | VENDOR | Own shop + listings + orders |
| GET | `/api/vendors/:id` | — | Public vendor profile |
| POST | `/api/orders` | BUYER | Place an order |
| GET | `/api/orders` | JWT | Order list (filtered by role) |
| PATCH | `/api/orders/:id` | VENDOR/BODA/ADMIN/BUYER | Update order status (buyers can cancel PENDING only) |
| POST | `/api/subscriptions/pay` | VENDOR | Pay for a subscription plan |
| POST | `/api/payments/initiate` | BUYER | Start Pesapal MoMo payment |
| GET | `/api/payments/verify/:id` | JWT | Verify Pesapal payment status |
| GET | `/api/delivery/orders` | BODA | Rider's delivery queue |
| PATCH | `/api/delivery/orders/:id` | BODA | Update delivery status (Picked Up / Delivered) |
| GET | `/api/admin/stats` | ADMIN | Platform stats |
| GET | `/api/admin/users` | ADMIN | All users |
| GET | `/api/admin/orders` | ADMIN | All orders |
| GET | `/api/admin/vendors` | ADMIN | All vendors with user info |
| PATCH | `/api/admin/vendors/:id/activate` | ADMIN | Activate / deactivate a vendor |
| GET | `/api/admin/bodas` | ADMIN | All boda riders |
| GET | `/api/admin/subscriptions` | ADMIN | All subscriptions |
| PATCH | `/api/delivery/:id/assign` | ADMIN | Assign a boda rider to an order |
| GET | `/api/ws` | — | WebSocket endpoint (real-time) |

---

## Running Tests

**Rust integration tests** (require a local PostgreSQL database):
```bash
cd rust-backend
cargo test -- --test-threads=1
```

**Python smoke tests** (require the backend to be running):
```bash
pip install -r scripts/requirements.txt
pytest tests/test_api.py -v
```

---

## Deployment (Render)

The backend deploys to Render as a Docker service using `rust-backend/Dockerfile`.

Required environment variables on Render:
```
DATABASE_URL
JWT_SECRET
CLIENT_URL
PORT=5000
LOG_LEVEL=info
PESAPAL_CONSUMER_KEY
PESAPAL_CONSUMER_SECRET
CLOUDINARY_CLOUD_NAME
CLOUDINARY_API_KEY
CLOUDINARY_API_SECRET
```

---

## Roadmap

- [x] Role-based authentication (JWT + bcrypt)
- [x] Product listings with Cloudinary image upload
- [x] Pesapal MoMo payment integration
- [x] Vendor subscription plans
- [x] Boda delivery tracking
- [x] Rust/Actix-web backend
- [x] WebSocket real-time backend
- [x] Python analytics & test suite
- [x] Edit listing, cancel order, full admin & delivery management
- [x] Deploy Rust backend to Render
- [ ] Product ratings and reviews after delivery
- [ ] Subscription renewal reminder emails
- [ ] Mobile responsiveness polish

---

## Author

**Rebecca Nyandeng**  
Health Informatics · European Campus Rottal-Inn  
[github.com/rebecca-dotcom](https://github.com/rebecca-dotcom)
