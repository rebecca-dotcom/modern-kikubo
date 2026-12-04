import csv
import io
import os
from datetime import datetime

import httpx
from dotenv import load_dotenv
from fastapi import FastAPI, Form, Request
from fastapi.responses import HTMLResponse, RedirectResponse, StreamingResponse
from fastapi.templating import Jinja2Templates
from starlette.middleware.sessions import SessionMiddleware

load_dotenv()

RUST_API     = os.getenv("RUST_API_URL", "http://localhost:5000/api")
SESSION_KEY  = os.getenv("SESSION_SECRET", "kikubo-admin-dev-secret")
PORT         = int(os.getenv("PORT", 8080))

app = FastAPI(title="Kikubo Admin")
app.add_middleware(SessionMiddleware, secret_key=SESSION_KEY, https_only=False)

templates = Jinja2Templates(directory="templates")

ORDER_STATUSES = ["PENDING", "PAID", "PREPARING", "PICKED_UP", "DELIVERED", "CANCELLED"]
MONTH_NAMES = ["Jan","Feb","Mar","Apr","May","Jun","Jul","Aug","Sep","Oct","Nov","Dec"]
_PILL = {
    "PENDING":   "pill-pending",
    "PAID":      "pill-paid",
    "ACTIVE":    "pill-paid",
    "PREPARING": "pill-preparing",
    "PICKED_UP": "pill-picked-up",
    "DELIVERED": "pill-delivered",
    "CANCELLED": "pill-cancelled",
    "EXPIRED":   "pill-cancelled",
    "FAILED":    "pill-danger",
    "SUCCESS":   "pill-paid",
}
_STATUS_COLORS = {
    "PENDING":   "#d97706",
    "PAID":      "#2F7D5B",
    "PREPARING": "#2563eb",
    "PICKED_UP": "#7c3aed",
    "DELIVERED": "#1a6b3a",
    "CANCELLED": "#dc2626",
}

def fmt(n) -> str:
    try:
        return f"{int(n or 0):,}"
    except Exception:
        return "0"

def fmt_date(d) -> str:
    if not d:
        return "—"
    try:
        s = str(d)
        return datetime.fromisoformat(s.replace("Z", "+00:00")).strftime("%d %b %Y")
    except Exception:
        return str(d)[:10] if d else "—"

def pill(s: str) -> str:
    return _PILL.get(s or "", "pill-pending")

def status_display(s: str) -> str:
    return (s or "").replace("_", " ")

templates.env.globals.update(fmt=fmt, fmt_date=fmt_date, pill=pill, status_display=status_display)

# ── helpers ───────────────────────────────────────────────────────────────────

def tok(request: Request):
    return request.session.get("token")

def hdrs(request: Request) -> dict:
    t = tok(request)
    return {"Authorization": f"Bearer {t}"} if t else {}

def login_redirect():
    return RedirectResponse("/login", status_code=302)

async def api_get(path: str, headers: dict):
    async with httpx.AsyncClient() as c:
        r = await c.get(f"{RUST_API}{path}", headers=headers, timeout=10)
        r.raise_for_status()
        return r.json()

async def api_post(path: str, headers: dict, body: dict):
    async with httpx.AsyncClient() as c:
        r = await c.post(f"{RUST_API}{path}", headers=headers, json=body, timeout=10)
        r.raise_for_status()
        return r.json()

async def api_patch(path: str, headers: dict, body: dict):
    async with httpx.AsyncClient() as c:
        r = await c.patch(f"{RUST_API}{path}", headers=headers, json=body, timeout=10)
        r.raise_for_status()
        return r.json()

def bar_data(values: list, labels: list, colors: list | None = None) -> list[dict]:
    max_v = max(values, default=1) or 1
    return [
        {
            "label": lbl,
            "value": val,
            "pct":   round(val / max_v * 100, 1),
            "color": (colors[i] if colors else "#2F7D5B"),
            "text":  f"{val // 1000}k" if val >= 1000 else str(val),
        }
        for i, (lbl, val) in enumerate(zip(labels, values))
    ]

PAGE_SIZE = 50

def paginate(items: list, page: int) -> dict:
    page  = max(1, page)
    total = len(items)
    pages = max(1, -(-total // PAGE_SIZE))   # ceil division
    page  = min(page, pages)
    start = (page - 1) * PAGE_SIZE
    return {
        "items":    items[start : start + PAGE_SIZE],
        "page":     page,
        "pages":    pages,
        "total":    total,
        "has_prev": page > 1,
        "has_next": page < pages,
    }

def ctx(request: Request, extra: dict = None) -> dict:
    base = {
        "request":   request,
        "user_name": request.session.get("user_name", "Admin"),
        "active_tab": "",
    }
    if extra:
        base.update(extra)
    return base

# ── auth ──────────────────────────────────────────────────────────────────────

@app.get("/", response_class=HTMLResponse)
async def root(request: Request):
    return RedirectResponse("/overview" if tok(request) else "/login", status_code=302)

@app.get("/login", response_class=HTMLResponse)
async def login_page(request: Request):
    return templates.TemplateResponse("login.html", {"request": request, "error": ""})

@app.post("/login", response_class=HTMLResponse)
async def login_submit(
    request:  Request,
    email:    str = Form(...),
    password: str = Form(...),
):
    try:
        async with httpx.AsyncClient() as c:
            r = await c.post(f"{RUST_API}/auth/login",
                             json={"email": email, "password": password}, timeout=10)
            if r.status_code != 200:
                raise ValueError("Invalid email or password")
            token = r.json().get("token")
            if not token:
                raise ValueError("No token returned")
            me = await c.get(f"{RUST_API}/auth/me",
                             headers={"Authorization": f"Bearer {token}"}, timeout=10)
            user = me.json()
            if user.get("role") != "ADMIN":
                raise ValueError("Access restricted to administrators")
            request.session["token"]     = token
            request.session["user_name"] = user.get("name", "Admin")
        return RedirectResponse("/overview", status_code=302)
    except Exception as exc:
        return templates.TemplateResponse(
            "login.html", {"request": request, "error": str(exc)}
        )

@app.get("/logout")
async def logout(request: Request):
    request.session.clear()
    return login_redirect()

# ── overview ──────────────────────────────────────────────────────────────────

@app.get("/overview", response_class=HTMLResponse)
async def overview(request: Request):
    if not tok(request):
        return login_redirect()
    h = hdrs(request)
    try:
        stats  = await api_get("/admin/stats",  h)
        orders = await api_get("/admin/orders", h)
    except Exception:
        stats, orders = {}, []

    monthly     = stats.get("monthly_chart", [])[-6:]
    max_rev     = max((d["amount"] for d in monthly), default=1) or 1
    rev_bars    = [
        {
            "month": MONTH_NAMES[int(d["month"][5:]) - 1],
            "year":  d["month"][:4],
            "pct":   round(d["amount"] / max_rev * 100, 1),
            "text":  f"{d['amount']//1000}k" if d["amount"] >= 1000 else str(d["amount"]),
        }
        for d in monthly
    ]

    sc          = {s: sum(1 for o in orders if o.get("status") == s) for s in ORDER_STATUSES}
    max_sc      = max(sc.values(), default=1) or 1
    status_bars = [
        {"label": s.replace("_"," "), "pct": round(sc[s]/max_sc*100,1),
         "count": sc[s], "color": _STATUS_COLORS.get(s,"#888")}
        for s in ORDER_STATUSES
    ]

    return templates.TemplateResponse("overview.html", ctx(request, {
        "active_tab":    "overview",
        "stats":         stats,
        "rev_bars":      rev_bars,
        "status_bars":   status_bars,
        "has_orders":    any(sc.values()),
        "recent_orders": orders[:10],
    }))

# ── orders ────────────────────────────────────────────────────────────────────

@app.get("/orders", response_class=HTMLResponse)
async def orders_page(request: Request, status: str = "ALL", page: int = 1):
    if not tok(request):
        return login_redirect()
    h = hdrs(request)
    try:
        orders = await api_get("/admin/orders", h)
        bodas  = await api_get("/admin/bodas",  h)
    except Exception:
        orders, bodas = [], []

    filtered = orders if status == "ALL" else [o for o in orders if o.get("status") == status]
    pag = paginate(filtered, page)
    return templates.TemplateResponse("orders.html", ctx(request, {
        "active_tab": "orders",
        "orders":     pag["items"],
        "pag":        pag,
        "bodas":      [b for b in bodas if b.get("isActive")],
        "statuses":   ORDER_STATUSES,
        "current":    status,
    }))

@app.get("/orders/{order_id}", response_class=HTMLResponse)
async def order_detail(request: Request, order_id: str):
    if not tok(request):
        return login_redirect()
    h = hdrs(request)
    try:
        orders = await api_get("/admin/orders", h)
        order  = next((o for o in orders if o["id"] == order_id), None)
        bodas  = await api_get("/admin/bodas", h)
    except Exception:
        order, bodas = None, []

    if not order:
        return RedirectResponse("/orders", status_code=302)

    return templates.TemplateResponse("order_detail.html", ctx(request, {
        "active_tab": "orders",
        "order":      order,
        "bodas":      [b for b in bodas if b.get("isActive")],
    }))

@app.post("/orders/{order_id}/assign")
async def assign_rider(request: Request, order_id: str, boda_id: str = Form(...)):
    if not tok(request):
        return login_redirect()
    try:
        await api_patch(f"/delivery/{order_id}/assign", hdrs(request), {"boda_id": boda_id})
    except Exception:
        pass
    return RedirectResponse(f"/orders/{order_id}", status_code=303)

# ── vendors ───────────────────────────────────────────────────────────────────

@app.get("/vendors", response_class=HTMLResponse)
async def vendors_page(request: Request, q: str = ""):
    if not tok(request):
        return login_redirect()
    try:
        vendors = await api_get("/admin/vendors", hdrs(request))
    except Exception:
        vendors = []

    if q:
        ql = q.lower()
        vendors = [v for v in vendors
                   if ql in v.get("shopName","").lower()
                   or ql in (v.get("user") or {}).get("name","").lower()]

    return templates.TemplateResponse("vendors.html", ctx(request, {
        "active_tab": "vendors",
        "vendors":    vendors,
        "q":          q,
    }))

@app.post("/vendors/{vendor_id}/toggle")
async def toggle_vendor(request: Request, vendor_id: str, is_active: bool = Form(...)):
    if not tok(request):
        return login_redirect()
    try:
        await api_patch(f"/admin/vendors/{vendor_id}/activate",
                        hdrs(request), {"is_active": is_active})
    except Exception:
        pass
    return RedirectResponse("/vendors", status_code=303)

# ── riders ────────────────────────────────────────────────────────────────────

@app.get("/riders", response_class=HTMLResponse)
async def riders_page(request: Request, error: str = ""):
    if not tok(request):
        return login_redirect()
    try:
        bodas  = await api_get("/admin/bodas",  hdrs(request))
        orders = await api_get("/admin/orders", hdrs(request))
    except Exception:
        bodas, orders = [], []

    for b in bodas:
        plate = b.get("plateNo","")
        b["assigned"]  = sum(1 for o in orders if (o.get("boda") or {}).get("plateNo") == plate)
        b["completed"] = sum(1 for o in orders
                             if (o.get("boda") or {}).get("plateNo") == plate
                             and o.get("status") == "DELIVERED")

    return templates.TemplateResponse("riders.html", ctx(request, {
        "active_tab": "riders",
        "bodas":      bodas,
        "error":      error,
    }))

@app.post("/riders/register")
async def register_rider(
    request:  Request,
    name:     str = Form(...),
    email:    str = Form(...),
    phone:    str = Form(""),
    password: str = Form(...),
    plate_no: str = Form(...),
):
    if not tok(request):
        return login_redirect()
    try:
        await api_post("/admin/bodas", hdrs(request), {
            "name":     name,
            "email":    email,
            "phone":    phone or None,
            "password": password,
            "plate_no": plate_no,
        })
        return RedirectResponse("/riders", status_code=303)
    except Exception as exc:
        msg = "Registration failed"
        try:
            msg = exc.response.json().get("error", msg)
        except Exception:
            pass
        return RedirectResponse(f"/riders?error={msg}", status_code=303)

@app.post("/riders/{boda_id}/toggle")
async def toggle_rider(request: Request, boda_id: str, is_active: bool = Form(...)):
    if not tok(request):
        return login_redirect()
    try:
        await api_patch(f"/admin/bodas/{boda_id}/activate",
                        hdrs(request), {"is_active": is_active})
    except Exception:
        pass
    return RedirectResponse("/riders", status_code=303)

# ── subscriptions ─────────────────────────────────────────────────────────────

@app.get("/subscriptions", response_class=HTMLResponse)
async def subscriptions_page(request: Request, status: str = "ALL", page: int = 1):
    if not tok(request):
        return login_redirect()
    try:
        subs = await api_get("/admin/subscriptions", hdrs(request))
    except Exception:
        subs = []

    filtered = subs if status == "ALL" else [s for s in subs if s.get("status") == status]
    pag = paginate(filtered, page)
    return templates.TemplateResponse("subscriptions.html", ctx(request, {
        "active_tab": "subscriptions",
        "subs":       pag["items"],
        "pag":        pag,
        "current":    status,
    }))

# ── payments ──────────────────────────────────────────────────────────────────

@app.get("/payments", response_class=HTMLResponse)
async def payments_page(request: Request, page: int = 1):
    if not tok(request):
        return login_redirect()
    try:
        payments = await api_get("/admin/payments", hdrs(request))
    except Exception:
        payments = []

    pag = paginate(payments, page)
    return templates.TemplateResponse("payments.html", ctx(request, {
        "active_tab": "payments",
        "payments":   pag["items"],
        "pag":        pag,
    }))

# ── activity ──────────────────────────────────────────────────────────────────

@app.get("/activity", response_class=HTMLResponse)
async def activity_page(request: Request):
    if not tok(request):
        return login_redirect()
    h = hdrs(request)
    try:
        users  = await api_get("/admin/users",         h)
        subs   = await api_get("/admin/subscriptions", h)
        orders = await api_get("/admin/orders",        h)
    except Exception:
        users, subs, orders = [], [], []

    deliveries = [o for o in orders if o.get("boda")]

    return templates.TemplateResponse("activity.html", ctx(request, {
        "active_tab":  "activity",
        "users":       users[:20],
        "subs":        subs[:10],
        "deliveries":  deliveries[:10],
    }))

# ── users ─────────────────────────────────────────────────────────────────────

@app.get("/users", response_class=HTMLResponse)
async def users_page(request: Request, role: str = "ALL", q: str = "", page: int = 1):
    if not tok(request):
        return login_redirect()
    try:
        users = await api_get("/admin/users", hdrs(request))
    except Exception:
        users = []

    if role != "ALL":
        users = [u for u in users if u.get("role") == role]
    if q:
        ql = q.lower()
        users = [u for u in users
                 if ql in u.get("name","").lower() or ql in u.get("email","").lower()]

    pag = paginate(users, page)
    return templates.TemplateResponse("users.html", ctx(request, {
        "active_tab":   "users",
        "users":        pag["items"],
        "pag":          pag,
        "current_role": role,
        "q":            q,
    }))

# ── products ──────────────────────────────────────────────────────────────────

@app.get("/products", response_class=HTMLResponse)
async def products_page(request: Request, avail: str = "ALL", q: str = "", page: int = 1):
    if not tok(request):
        return login_redirect()
    try:
        products = await api_get("/admin/products", hdrs(request))
    except Exception:
        products = []

    if avail == "AVAILABLE":
        products = [p for p in products if p.get("isAvailable")]
    elif avail == "HIDDEN":
        products = [p for p in products if not p.get("isAvailable")]
    if q:
        ql = q.lower()
        products = [p for p in products if ql in p.get("title","").lower()]

    pag = paginate(products, page)
    return templates.TemplateResponse("products.html", ctx(request, {
        "active_tab":    "products",
        "products":      pag["items"],
        "pag":           pag,
        "current_avail": avail,
        "q":             q,
    }))

@app.post("/products/{product_id}/toggle")
async def toggle_product(request: Request, product_id: str):
    if not tok(request):
        return login_redirect()
    try:
        await api_patch(f"/admin/products/{product_id}/toggle", hdrs(request), {})
    except Exception:
        pass
    return RedirectResponse("/products", status_code=303)

# ── reports ───────────────────────────────────────────────────────────────────

@app.get("/reports", response_class=HTMLResponse)
async def reports_page(request: Request):
    if not tok(request):
        return login_redirect()
    h = hdrs(request)
    try:
        stats    = await api_get("/admin/stats",         h)
        orders   = await api_get("/admin/orders",        h)
        subs     = await api_get("/admin/subscriptions", h)
        payments = await api_get("/admin/payments",      h)
        vendors  = await api_get("/admin/vendors",       h)
        bodas    = await api_get("/admin/bodas",         h)
        users    = await api_get("/admin/users",         h)
    except Exception:
        stats, orders, subs, payments, vendors, bodas, users = {}, [], [], [], [], [], []

    sc = {s: sum(1 for o in orders if o.get("status") == s) for s in ORDER_STATUSES}
    max_sc = max(sc.values(), default=1) or 1
    status_bars = [
        {"label": s.replace("_"," "), "pct": round(sc[s]/max_sc*100,1),
         "count": sc[s], "color": _STATUS_COLORS.get(s,"#888")}
        for s in ORDER_STATUSES
    ]

    return templates.TemplateResponse("reports.html", ctx(request, {
        "active_tab":      "reports",
        "stats":           stats,
        "total_orders":    len(orders),
        "total_subs":      len(subs),
        "total_payments":  len(payments),
        "total_vendors":   len(vendors),
        "total_bodas":     len(bodas),
        "total_users":     len(users),
        "has_orders":      any(sc.values()),
        "status_bars":     status_bars,
    }))

# ── csv exports ───────────────────────────────────────────────────────────────

def _csv_response(filename: str, rows: list[dict], cols: list[str]) -> StreamingResponse:
    buf = io.StringIO()
    w   = csv.DictWriter(buf, fieldnames=cols, extrasaction="ignore")
    w.writeheader()
    w.writerows(rows)
    buf.seek(0)
    return StreamingResponse(
        iter([buf.getvalue()]),
        media_type="text/csv",
        headers={"Content-Disposition": f"attachment; filename={filename}"},
    )

@app.get("/export/orders")
async def export_orders(request: Request):
    if not tok(request):
        return login_redirect()
    rows = await api_get("/admin/orders", hdrs(request))
    flat = [
        {
            "id":      r["id"],
            "buyer":   (r.get("buyer") or {}).get("name",""),
            "email":   (r.get("buyer") or {}).get("email",""),
            "vendor":  (r.get("vendor") or {}).get("shopName",""),
            "amount":  r.get("totalAmount",""),
            "status":  r.get("status",""),
            "address": r.get("deliveryAddress",""),
            "date":    fmt_date(r.get("createdAt")),
        }
        for r in rows
    ]
    return _csv_response("orders.csv", flat, ["id","buyer","email","vendor","amount","status","address","date"])

@app.get("/export/subscriptions")
async def export_subscriptions(request: Request):
    if not tok(request):
        return login_redirect()
    rows = await api_get("/admin/subscriptions", hdrs(request))
    flat = [
        {
            "id":      r["id"],
            "shop":    (r.get("vendor") or {}).get("shopName",""),
            "owner":   ((r.get("vendor") or {}).get("user") or {}).get("name",""),
            "plan":    r.get("plan",""),
            "amount":  r.get("amount",""),
            "status":  r.get("status",""),
            "paid_at": fmt_date(r.get("paidAt")),
            "expires": fmt_date(r.get("expiresAt")),
        }
        for r in rows
    ]
    return _csv_response("subscriptions.csv", flat, ["id","shop","owner","plan","amount","status","paid_at","expires"])

@app.get("/export/payments")
async def export_payments(request: Request):
    if not tok(request):
        return login_redirect()
    rows = await api_get("/admin/payments", hdrs(request))
    flat = [
        {
            "id":        r["id"],
            "buyer":     (r.get("buyer") or {}).get("name",""),
            "amount":    r.get("amount",""),
            "method":    r.get("method",""),
            "status":    r.get("status",""),
            "reference": r.get("reference",""),
            "date":      fmt_date(r.get("createdAt")),
        }
        for r in rows
    ]
    return _csv_response("payments.csv", flat, ["id","buyer","amount","method","status","reference","date"])

# ── entry point ───────────────────────────────────────────────────────────────

if __name__ == "__main__":
    import uvicorn
    uvicorn.run("main:app", host="0.0.0.0", port=PORT, reload=True)
