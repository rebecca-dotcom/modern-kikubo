#!/usr/bin/env python3
"""
health_check.py — Smoke-test every Modern Kikubo API endpoint.

Sends a request to each route and prints a colour-coded status table
showing HTTP code and response time. Useful after every deployment.

Usage:
    pip install -r scripts/requirements.txt

    # Check local dev server
    python scripts/health_check.py

    # Check production
    python scripts/health_check.py --url https://modern-kikubo-api.onrender.com

    # With a JWT (for authenticated routes)
    python scripts/health_check.py --token eyJhbGc...
"""

import argparse
import sys
import time
import requests

DEFAULT_BASE = "http://localhost:5000"

# (method, path, needs_auth, description)
ROUTES = [
    ("GET",  "/api/health",          False, "Health check"),
    ("GET",  "/api/products",        False, "Browse products"),
    ("POST", "/api/auth/login",      False, "Login"),
    ("GET",  "/api/auth/me",         True,  "Current user profile"),
    ("GET",  "/api/orders",          True,  "Order list"),
    ("GET",  "/api/admin/stats",     True,  "Admin dashboard stats"),
    ("GET",  "/api/vendors/me",      True,  "Vendor profile"),
    ("GET",  "/api/delivery/orders", True,  "Rider delivery queue"),
]

GREEN  = "\033[92m"
YELLOW = "\033[93m"
RED    = "\033[91m"
RESET  = "\033[0m"
BOLD   = "\033[1m"


def colour(code: int, needs_auth: bool, has_token: bool) -> str:
    if needs_auth and not has_token:
        # Expect 401 when no token — that is correct behaviour.
        return GREEN if code == 401 else RED
    if code < 300:
        return GREEN
    if code < 500:
        return YELLOW
    return RED


def run(base: str, token: str | None):
    headers = {"Authorization": f"Bearer {token}"} if token else {}

    print(f"\n{BOLD}Modern Kikubo — API Health Check{RESET}")
    print(f"Target : {base}")
    print(f"Token  : {'provided' if token else 'none (authenticated routes expect 401)'}\n")

    col = f"{'METHOD':<7} {'PATH':<40} {'STATUS':<8} {'ms':<7} DESCRIPTION"
    print(col)
    print("─" * len(col))

    for method, path, needs_auth, desc in ROUTES:
        url  = f"{base}{path}"
        hdrs = headers if needs_auth else {}
        body = {"email": "probe@test.com", "password": "probe"} if path.endswith("login") else None

        t0 = time.monotonic()
        try:
            r  = requests.request(method, url, headers=hdrs, json=body, timeout=10)
            ms = int((time.monotonic() - t0) * 1000)
            c  = colour(r.status_code, needs_auth, bool(token))
            print(f"{method:<7} {path:<40} {c}{r.status_code:<8}{RESET} {ms:<7} {desc}")
        except requests.exceptions.ConnectionError:
            print(f"{method:<7} {path:<40} {RED}{'OFFLINE':<8}{RESET} {'—':<7} {desc}")
        except requests.exceptions.Timeout:
            print(f"{method:<7} {path:<40} {YELLOW}{'TIMEOUT':<8}{RESET} {'—':<7} {desc}")

    print()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Modern Kikubo API health checker")
    parser.add_argument("--url",   default=DEFAULT_BASE, help="API base URL")
    parser.add_argument("--token", default=None,         help="JWT for authenticated routes")
    args = parser.parse_args()
    run(args.url, args.token)
