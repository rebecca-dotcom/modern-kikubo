"""Integration tests: drive a running Modern Kikubo API over HTTP, as the website does.

Start the API against a local database, then run:

    python -m unittest discover -s tests -v

API_URL defaults to http://localhost:5000/api. Set ADMIN_EMAIL and ADMIN_PASSWORD
to the same values as the API to include the admin test. Only the standard library is used.
"""
import json
import os
import unittest
import urllib.error
import urllib.request
import uuid
from urllib.parse import urlparse

API = os.getenv("API_URL", "http://localhost:5000/api").rstrip("/")

# These tests create accounts and listings, so they must never touch the live site.
if urlparse(API).hostname not in ("localhost", "127.0.0.1", "::1"):
    raise SystemExit("Run these tests against a local API only.")


def call(method, path, body=None, token=None):
    """Sends one request and returns (status, decoded JSON or text)."""
    request = urllib.request.Request(
        API + path,
        method=method,
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
    )
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            status, raw = response.status, response.read()
    except urllib.error.HTTPError as error:
        status, raw = error.code, error.read()
    try:
        return status, json.loads(raw)
    except ValueError:
        return status, raw.decode(errors="replace")


def new_user(role):
    """A sign-up form with a unique email, phone and password."""
    unique = uuid.uuid4()
    return {
        "name": f"Test {role.title()}",
        "email": f"{unique.hex}@test.example",
        "phone": "07" + str(unique.int)[:10],
        "password": uuid.uuid4().hex,
        "role": role,
    }


def sign_up(role):
    status, data = call("POST", "/auth/register", new_user(role))
    if status != 201:
        raise AssertionError(f"sign-up failed: {status} {data}")
    return data["token"]


def listing(title):
    return {"title": title, "description": "A test item", "price": 20000, "category": "WOMEN",
            "size": "M", "condition": "GOOD", "photos": []}


class MarketplaceTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.seller = sign_up("VENDOR")
        cls.buyer = sign_up("BUYER")
        call("POST", "/vendors/register", {"shopName": "Test Shop", "location": "Owino"}, cls.seller)
        call("POST", "/subscriptions/pay",
             {"plan": "MONTHLY", "phone": "0700000000", "provider": "MTN"}, cls.seller)
        status, cls.product = call("POST", "/products", listing("Test dress"), cls.seller)
        if status != 201:
            raise AssertionError(f"could not add a listing: {status} {cls.product}")

    def test_api_is_up(self):
        self.assertEqual(call("GET", "/health")[0], 200)

    def test_sign_up_then_log_in(self):
        user = new_user("BUYER")
        self.assertEqual(call("POST", "/auth/register", user)[0], 201)
        status, data = call("POST", "/auth/login", {"email": user["email"], "password": user["password"]})
        self.assertEqual(status, 200)
        self.assertNotIn("password", data["user"])

    def test_wrong_password_is_refused(self):
        user = new_user("BUYER")
        call("POST", "/auth/register", user)
        status, _ = call("POST", "/auth/login", {"email": user["email"], "password": uuid.uuid4().hex})
        self.assertIn(status, (400, 401))

    def test_nobody_can_sign_up_as_admin_or_rider(self):
        for role in ("ADMIN", "BODA"):
            with self.subTest(role=role):
                self.assertEqual(call("POST", "/auth/register", new_user(role))[0], 400)

    def test_listing_shows_shop_name_and_location(self):
        status, data = call("GET", f"/products/{self.product['id']}")
        self.assertEqual(status, 200)
        self.assertEqual(data["vendor"], {"shopName": "Test Shop", "location": "Owino"})

    def test_seller_can_edit_and_delete_a_listing(self):
        _, item = call("POST", "/products", listing("Short-lived item"), self.seller)
        self.assertEqual(call("PATCH", f"/products/{item['id']}", {"price": 25000}, self.seller)[0], 200)
        self.assertEqual(call("GET", f"/products/{item['id']}")[1]["price"], 25000)
        self.assertLess(call("DELETE", f"/products/{item['id']}", token=self.seller)[0], 300)
        self.assertEqual(call("GET", f"/products/{item['id']}")[0], 404)

    def test_only_sellers_can_add_listings(self):
        self.assertEqual(call("POST", "/products", listing("Nope"))[0], 401)
        self.assertEqual(call("POST", "/products", listing("Nope"), self.buyer)[0], 403)

    def test_impossible_baskets_are_refused_and_leave_no_order(self):
        baskets = {
            "empty": [],
            "unknown item": [{"productId": "missing", "quantity": 1}],
            "zero quantity": [{"productId": self.product["id"], "quantity": 0}],
        }
        for name, items in baskets.items():
            with self.subTest(basket=name):
                status, _ = call("POST", "/payments/initiate", {
                    "phone": "0700000000", "network": "MTN",
                    "deliveryAddress": "Ntinda", "items": items}, self.buyer)
                self.assertEqual(status, 400)
        self.assertEqual(call("GET", "/orders", token=self.buyer), (200, []))

    def test_buyer_cannot_see_admin_figures(self):
        self.assertEqual(call("GET", "/admin/stats", token=self.buyer)[0], 403)


@unittest.skipUnless(os.getenv("ADMIN_EMAIL") and os.getenv("ADMIN_PASSWORD"),
                     "set ADMIN_EMAIL and ADMIN_PASSWORD to run")
class AdminTests(unittest.TestCase):
    def test_admin_can_log_in_and_see_figures(self):
        status, data = call("POST", "/auth/login", {
            "email": os.environ["ADMIN_EMAIL"], "password": os.environ["ADMIN_PASSWORD"]})
        self.assertEqual(status, 200)
        self.assertEqual(data["user"]["role"], "ADMIN")
        self.assertEqual(call("GET", "/admin/stats", token=data["token"])[0], 200)


if __name__ == "__main__":
    unittest.main()
