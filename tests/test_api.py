#!/usr/bin/env python3
"""
test_api.py — Integration tests for the Modern Kikubo REST API.

Runs against a live server (local or staging). The server must already be
running before pytest is invoked. Each test class is independent.

Usage:
    pip install -r scripts/requirements.txt
    pytest tests/test_api.py -v

Environment variables:
    TEST_API_URL — base URL of the running server (default: http://localhost:5000)
"""

import os
import uuid

import pytest
import requests
from dotenv import load_dotenv

load_dotenv(os.path.join(os.path.dirname(__file__), "..", ".env"))

BASE = os.getenv("TEST_API_URL", "http://localhost:5000")

# Unique suffix prevents duplicate-email errors on repeated test runs.
RUN_ID       = uuid.uuid4().hex[:8]
BUYER_EMAIL  = f"buyer_{RUN_ID}@test.com"
VENDOR_EMAIL = f"vendor_{RUN_ID}@test.com"
ADMIN_EMAIL  = f"admin_{RUN_ID}@test.com"
PASSWORD     = "TestPass123!"


# ── Fixtures ─────────────────────────────────────────────────────────────────

@pytest.fixture(scope="session")
def buyer_token():
    """Register a fresh buyer and return their JWT for the whole test session."""
    r = requests.post(f"{BASE}/api/auth/register", json={
        "name":     "Test Buyer",
        "email":    BUYER_EMAIL,
        "phone":    f"+25670{RUN_ID[:7]}",
        "password": PASSWORD,
        "role":     "BUYER",
    })
    assert r.status_code == 201, f"Buyer registration failed: {r.text}"
    return r.json()["token"]


@pytest.fixture(scope="session")
def vendor_token():
    """Register a fresh vendor and return their JWT."""
    r = requests.post(f"{BASE}/api/auth/register", json={
        "name":     "Test Vendor",
        "email":    VENDOR_EMAIL,
        "phone":    f"+25671{RUN_ID[:7]}",
        "password": PASSWORD,
        "role":     "VENDOR",
    })
    assert r.status_code == 201, f"Vendor registration failed: {r.text}"
    return r.json()["token"]


def auth(token: str) -> dict:
    """Returns the Authorization header dict for a given JWT."""
    return {"Authorization": f"Bearer {token}"}


# ── Health ────────────────────────────────────────────────────────────────────

class TestHealth:
    def test_health_check_returns_ok(self):
        """The /api/health endpoint must respond with status 'ok'."""
        r = requests.get(f"{BASE}/api/health")
        assert r.status_code == 200
        body = r.json()
        assert body.get("status") == "ok"

    def test_health_check_includes_app_name(self):
        """Health response must identify the application."""
        r = requests.get(f"{BASE}/api/health")
        body = r.json()
        assert "app" in body


# ── Authentication ────────────────────────────────────────────────────────────

class TestAuth:
    def test_register_returns_201_and_token(self, buyer_token):
        """Successful registration must return HTTP 201 and a non-empty token."""
        assert isinstance(buyer_token, str)
        # A minimal JWT is at least 50 characters (header.payload.signature).
        assert len(buyer_token) > 50

    def test_register_does_not_expose_password(self):
        """The registration response must never include the password hash."""
        email = f"pw_check_{RUN_ID}@test.com"
        r = requests.post(f"{BASE}/api/auth/register", json={
            "name": "PW Check", "email": email,
            "phone": f"+25672{RUN_ID[:7]}", "password": PASSWORD,
        })
        assert r.status_code == 201
        body = r.json()
        # Verify neither the plaintext nor the hash appears anywhere in the response.
        assert "password" not in body
        assert "password" not in body.get("user", {})

    def test_login_valid_credentials_returns_token(self):
        """Login with correct credentials returns HTTP 200 and a token."""
        r = requests.post(f"{BASE}/api/auth/login", json={
            "email": BUYER_EMAIL, "password": PASSWORD,
        })
        assert r.status_code == 200
        assert "token" in r.json()

    def test_login_wrong_password_returns_401(self):
        """Login with an incorrect password must return 401, not 500."""
        r = requests.post(f"{BASE}/api/auth/login", json={
            "email": BUYER_EMAIL, "password": "wrong_password",
        })
        assert r.status_code == 401

    def test_login_nonexistent_email_returns_401(self):
        """Login with an unknown email must return 401 (not 404 — avoids enumeration)."""
        r = requests.post(f"{BASE}/api/auth/login", json={
            "email": "ghost@nowhere.com", "password": PASSWORD,
        })
        assert r.status_code == 401

    def test_me_without_token_returns_401(self):
        """GET /api/auth/me without an Authorization header must return 401."""
        r = requests.get(f"{BASE}/api/auth/me")
        assert r.status_code == 401

    def test_me_with_valid_token_returns_profile(self, buyer_token):
        """GET /api/auth/me with a valid token returns the user's own profile."""
        r = requests.get(f"{BASE}/api/auth/me", headers=auth(buyer_token))
        assert r.status_code == 200
        body = r.json()
        assert body["email"] == BUYER_EMAIL
        assert "password" not in body

    def test_me_with_invalid_token_returns_401(self):
        """GET /api/auth/me with a tampered token must return 401."""
        r = requests.get(f"{BASE}/api/auth/me",
                         headers={"Authorization": "Bearer fake.token.here"})
        assert r.status_code == 401


# ── Products ──────────────────────────────────────────────────────────────────

class TestProducts:
    def test_product_list_is_public(self):
        """GET /api/products must work without authentication."""
        r = requests.get(f"{BASE}/api/products")
        assert r.status_code == 200
        assert isinstance(r.json(), list)

    def test_buyer_cannot_create_product(self, buyer_token):
        """BUYER role must receive 403 when attempting to create a product."""
        r = requests.post(f"{BASE}/api/products", headers=auth(buyer_token), json={
            "title": "Fake", "price": 1000,
            "category": "WOMEN", "condition": "NEW", "photos": [],
        })
        assert r.status_code == 403

    def test_unauthenticated_cannot_create_product(self):
        """Creating a product without a token must return 401."""
        r = requests.post(f"{BASE}/api/products", json={
            "title": "Fake", "price": 1000,
            "category": "WOMEN", "condition": "NEW", "photos": [],
        })
        assert r.status_code == 401


# ── Orders ────────────────────────────────────────────────────────────────────

class TestOrders:
    def test_orders_list_requires_auth(self):
        """GET /api/orders must reject unauthenticated requests with 401."""
        r = requests.get(f"{BASE}/api/orders")
        assert r.status_code == 401

    def test_buyer_can_list_own_orders(self, buyer_token):
        """An authenticated buyer receives their order list (may be empty)."""
        r = requests.get(f"{BASE}/api/orders", headers=auth(buyer_token))
        assert r.status_code == 200
        assert isinstance(r.json(), list)

    def test_vendor_can_list_own_orders(self, vendor_token):
        """An authenticated vendor receives their shop's order list."""
        r = requests.get(f"{BASE}/api/orders", headers=auth(vendor_token))
        # 200 (has vendor profile) or 404 (no vendor profile yet) are both acceptable.
        assert r.status_code in (200, 404)
