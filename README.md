# Modern Kikubo

**A multi-vendor second-hand clothes marketplace built for Uganda.**

**Live app:** [modern-kikubo.vercel.app](https://modern-kikubo.vercel.app)

Modern Kikubo connects buyers, vendors, and boda riders in a single platform. Vendors list second-hand clothes from physical markets like Owino; buyers browse and pay via Mobile Money (MTN MoMo / Airtel Money); boda riders handle last-mile delivery.

---

## One-click deploy

Two buttons: the first puts the API, admin panel and database on Render, the second puts the website on Vercel. You need a free GitHub, [Render](https://render.com) and [Vercel](https://vercel.com) account. Allow about 30 minutes, mostly waiting.

### Step 1: Backend on Render

[![Deploy to Render](https://render.com/images/deploy-to-render-button.svg)](https://render.com/deploy?repo=https://github.com/rebecca-dotcom/modern-kikubo)

Render asks for these values. The two security keys are generated for you.

| Field | What to type |
|---|---|
| `ADMIN_EMAIL` | The email you want for the admin login |
| `ADMIN_PASSWORD` | A new password, at least 8 characters |
| `CLIENT_URL` | `http://localhost` for now (changed in step 4) |
| `RUST_API_URL` | `http://localhost` for now (changed in step 2) |
| `GEMINI_API_KEY`, `PESAPAL_CONSUMER_KEY`, `PESAPAL_CONSUMER_SECRET` | Optional. Leave empty to skip AI descriptions and payments |

Click **Apply** and wait until both services say **Live**. The first API build takes about 15 minutes.

### Step 2: Connect the admin panel

1. Open `modern-kikubo-api` on Render and copy its address (`https://….onrender.com`).
2. Open `modern-kikubo-admin` → **Environment**, set `RUST_API_URL` to that address and save.

### Step 3: Website on Vercel

[![Deploy with Vercel](https://vercel.com/button)](https://vercel.com/new/clone?repository-url=https%3A%2F%2Fgithub.com%2Frebecca-dotcom%2Fmodern-kikubo&root-directory=client&project-name=modern-kikubo&repository-name=modern-kikubo&env=VITE_API_URL,VITE_ADMIN_URL&envDescription=VITE_API_URL%20is%20your%20Render%20API%20address%20ending%20in%20%2Fapi.%20VITE_ADMIN_URL%20is%20your%20Render%20admin%20address.)

| Field | What to type |
|---|---|
| `VITE_API_URL` | The API address **with `/api` at the end** |
| `VITE_ADMIN_URL` | The `modern-kikubo-admin` address |

### Step 4: Allow the website to use the API

On Render, open `modern-kikubo-api` → **Environment**, set `CLIENT_URL` to your Vercel address (for example `https://modern-kikubo.vercel.app`) and save.

### Check that it works

Register on the website as a seller, create a shop and add a listing. Then log in to the admin panel with `ADMIN_EMAIL` and `ADMIN_PASSWORD`.

### Good to know (free plans)

- Services sleep after 15 minutes without visitors. The first visit afterwards takes about a minute.
- A Render workspace can hold only **one** free database. If you already have one, the deploy cannot create another.
- A free Render database expires 30 days after creation and is deleted 14 days later unless upgraded.
- Uploaded photos go to the project's Cloudinary account.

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
| **Email notifications** | Order confirmation, payment confirmation, and subscription renewal reminders |
| **Product reviews** | Buyers can rate and review products after a confirmed delivery (1–5 stars + comment) |
| **Search & browse** | Search across all categories or filter within Women / Men / Children / Sports |
| **Admin panel** | Python/FastAPI dashboard for user management, vendor approval, order tracking, and platform stats |
| **Real-time backend** | WebSocket endpoint for live order status updates (actix-ws) |

---

## Tech Stack

### Frontend
- **React 19** + Vite 8
- React Router v7 (client-side routing)
- Axios (API calls)
- CSS (no UI library — all custom, mobile-first responsive)

### Backend (API)
- **Rust** + Actix-web 4 (async HTTP framework)
- **SQLx 0.7** — compile-time-verified PostgreSQL queries
- **bcrypt 0.15** — password hashing
- **jsonwebtoken 9** — JWT authentication (HS256)
- **lettre 0.11** — SMTP email via Gmail
- **actix-ws** — WebSocket real-time backend
- **reqwest** — outbound HTTP (Pesapal, Cloudinary)
- **tracing + tracing-actix-web** — structured JSON logging

### Admin Panel
- **Python 3.11** + FastAPI + Jinja2 templates
- Deployed as a separate web service on Render

### Database
- **PostgreSQL 15** — queries via SQLx (no ORM); schema auto-migrated on startup

### Services
- **Cloudinary** — product photo storage and CDN
- **Gmail** via lettre — transactional email (order, payment, renewal reminders)
- **Pesapal** — MoMo payment processing (MTN / Airtel)
- **Render** — backend + admin deployment
- **Vercel** — frontend deployment (CDN)

---

## Project Structure

```
modern-kikubo/
├── client/                      # React frontend (Vite)
│   └── src/
│       ├── api/                 # Axios instance + API helpers
│       ├── components/          # Navbar, DashboardLayout, ProductCard
│       ├── context/             # AuthContext (JWT + user state)
│       └── pages/               # Home, Category, ProductDetail, dashboards
├── rust-backend/                # Rust / Actix-web REST API
│   ├── src/
│   │   ├── main.rs              # Server entry point + background jobs
│   │   ├── db.rs                # Connection pool + schema auto-creation
│   │   ├── config.rs            # Settings from environment variables
│   │   ├── errors.rs            # Centralised AppError → HTTP responses
│   │   ├── email.rs             # lettre SMTP helpers (order, payment, renewal)
│   │   ├── middleware/          # JWT extractor (FromRequest)
│   │   ├── models/              # Serde structs (User, Product, Order, …)
│   │   └── routes/              # auth, products, orders, vendors, admin,
│   │                            # subscriptions, payments, delivery, reviews, ws
│   └── Cargo.toml
├── admin-py/                    # Python admin panel (FastAPI + Jinja2)
│   ├── main.py
│   ├── templates/
│   └── requirements.txt
├── docs/
│   ├── TECHNICAL.md             # Full architecture + local dev guide
│   └── wireframes.html          # Interactive wireframe prototype
└── .env                         # Environment variables (never committed)
```

---

## Data Models

```
User         — id, name, email, phone, password, role
Vendor       — shopName, location, description, isActive
Product      — title, description, price, category, size, condition, photos[]
Order        — buyer, vendor, boda, status, totalAmount, deliveryAddress, items[]
OrderItem    — product, quantity, price
Subscription — vendor, plan, amount, expiresAt, status
Payment      — order, amount, method, status, reference
Boda         — plateNo, isActive
Review       — orderId, buyerId, productId, rating (1-5), comment, createdAt
```

---

## User Roles

| Role | Access |
|---|---|
| **ADMIN** | Full platform management — vendors, orders, riders, subscriptions |
| **VENDOR** | Register a shop, upload listings, view orders, subscribe to activate |
| **BUYER** | Browse, search, buy, track orders, leave reviews after delivery |
| **BODA** | View assigned deliveries, mark picked up / delivered |

---

## Getting Started

### Prerequisites
- [Rust](https://rustup.rs/) 1.90+
- PostgreSQL 15
- Python 3.11+ (for the admin panel)
- A [Cloudinary](https://cloudinary.com) account (free tier works)

### 1. Clone the repository
```bash
git clone https://github.com/rebecca-dotcom/modern-kikubo.git
cd modern-kikubo
```

### 2. Set up environment variables

Create `rust-backend/.env` with:
```
DATABASE_URL=postgresql://user:pass@localhost/kikubo
JWT_SECRET=your_secret
CLIENT_URL=http://localhost:5173
ADMIN_EMAIL=you@example.com
ADMIN_PASSWORD=at_least_8_characters
GEMINI_API_KEY=...
PESAPAL_CONSUMER_KEY=...
PESAPAL_CONSUMER_SECRET=...
GMAIL_USER=...
GMAIL_APP_PASS=...
```

### 3. Run the Rust backend
```bash
cd rust-backend
cargo run
# Server starts on http://localhost:5000
# Database tables are auto-created on first run
```

### 4. Run the React frontend
```bash
cd client
npm install
npm run dev
# Frontend starts on http://localhost:5173
```

### 5. Run the Python admin panel (optional)
```bash
cd admin-py
pip install -r requirements.txt
uvicorn main:app --reload --port 8080
# Admin panel at http://localhost:8080
```

### 6. Run the Python integration tests (optional)
With the API running against a local database:
```bash
python -m unittest discover -s tests -v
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
| GET | `/api/products/:id/reviews` | — | Product reviews + average rating |
| POST | `/api/reviews` | BUYER | Submit a review (requires delivered order) |
| POST | `/api/vendors/register` | VENDOR | Create a shop |
| GET | `/api/vendors/me` | VENDOR | Own shop + listings + orders |
| GET | `/api/vendors/:id` | — | Public vendor profile |
| POST | `/api/orders` | BUYER | Place an order |
| GET | `/api/orders` | JWT | Order list (filtered by role) |
| PATCH | `/api/orders/:id` | VENDOR/BODA/ADMIN/BUYER | Update order status |
| POST | `/api/subscriptions/pay` | VENDOR | Pay for a subscription plan |
| POST | `/api/payments/initiate` | BUYER | Start Pesapal MoMo payment |
| GET | `/api/payments/verify/:id` | JWT | Verify Pesapal payment status |
| GET | `/api/delivery/orders` | BODA | Rider's delivery queue |
| PATCH | `/api/delivery/orders/:id` | BODA | Update delivery status |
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

## Deployment

### Rust API — `modern-kikubo.onrender.com`
Deployed as a web service on Render. Environment variables are set in the Render dashboard (never in git).

### Python Admin — `modern-kikubo-admin.onrender.com`
Separate Render web service. Root directory: `admin-py`. Start command: `uvicorn main:app --host 0.0.0.0 --port $PORT`.

### React Frontend — `modern-kikubo.vercel.app`
Deployed to Vercel. `VITE_API_URL` and `VITE_ADMIN_URL` set as Vercel environment variables.

---

## Roadmap

- [x] Role-based authentication (JWT + bcrypt)
- [x] Product listings with Cloudinary image upload
- [x] Pesapal MoMo payment integration
- [x] Vendor subscription plans
- [x] Boda delivery tracking
- [x] Email notifications (order, payment)
- [x] Rust/Actix-web backend
- [x] WebSocket real-time backend
- [x] Edit listing, cancel order, full admin & delivery management
- [x] Deploy Rust backend + Python admin to Render
- [x] Product ratings and reviews after delivery
- [x] Subscription renewal reminder emails
- [x] Mobile responsiveness polish
- [x] Rust integration tests
- [x] Python integration tests
- [x] GitHub Actions CI/CD pipeline

---

## Author

**Rebecca Nyandeng Atem**  
Health Informatics · European Campus Rottal-Inn  
[github.com/rebecca-dotcom](https://github.com/rebecca-dotcom)
