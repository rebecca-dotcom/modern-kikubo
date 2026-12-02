// routes/payments.js — Pesapal v3 payment integration
//
// Payment flow (3 steps):
//   1. POST /initiate  — buyer triggers checkout; we create an Order in DB,
//                        then submit it to Pesapal who returns a redirect_url.
//   2. Browser redirect — buyer is sent to Pesapal's hosted payment page
//                        and completes Mobile Money (MTN or Airtel Uganda).
//   3. GET /verify/:id — after Pesapal redirects back to /payment/callback,
//                        the frontend calls this endpoint which asks Pesapal
//                        for the final status and updates Order + Payment records.
//
// Pesapal sandbox (cybqa.pesapal.com) is used throughout; switch BASE to
// pay.pesapal.com and update credentials for production.

const router  = require('express').Router();
const axios   = require('axios');
const { PrismaClient } = require('@prisma/client');
const auth    = require('../middleware/auth');

const prisma  = new PrismaClient();

// Pesapal API v3 sandbox base URL and required headers for every call.
const BASE    = 'https://cybqa.pesapal.com/pesapalv3/api';
const HEADERS = { 'Content-Type': 'application/json', Accept: 'application/json' };

// In-memory cache for the Pesapal access token and IPN registration id.
// A single server process is fine here; a multi-instance deploy would need
// these stored in Redis or the database instead.
let _token = null, _tokenExpiry = 0, _ipnId = null;

// Fetches (or reuses) the Pesapal OAuth token.
// Pesapal tokens have a ~5-minute lifetime; we subtract 60 s as a safety buffer
// so we never send a token that is about to expire mid-request.
async function getToken() {
  if (_token && Date.now() < _tokenExpiry) return _token;
  const { data } = await axios.post(
    `${BASE}/Auth/RequestToken`,
    { consumer_key: process.env.PESAPAL_CONSUMER_KEY, consumer_secret: process.env.PESAPAL_CONSUMER_SECRET },
    { headers: HEADERS }
  );
  _token       = data.token;
  _tokenExpiry = new Date(data.expiryDate).getTime() - 60000; // 1-min buffer
  return _token;
}

// Registers our callback URL with Pesapal as an IPN (Instant Payment Notification)
// endpoint and caches the returned ipn_id for all subsequent order submissions.
// Pesapal requires this id to know where to send payment status updates.
async function getIpnId(token) {
  if (_ipnId) return _ipnId; // already registered this session
  const clientUrl = process.env.CLIENT_URL || 'http://localhost:5173';
  const { data } = await axios.post(
    `${BASE}/URLSetup/RegisterIPN`,
    { url: `${clientUrl}/payment/callback`, ipn_notification_type: 'GET' },
    { headers: { ...HEADERS, Authorization: `Bearer ${token}` } }
  );
  _ipnId = data.ipn_id;
  return _ipnId;
}

// POST /api/payments/initiate
// Step 1 of the payment flow. Creates the Order record, then submits it to
// Pesapal's sandbox. Returns the redirect_url so the React frontend can send
// the buyer to Pesapal's hosted checkout page.
router.post('/initiate', auth, async (req, res) => {
  try {
    const { phone, network, amount, vendorId, deliveryAddress, items } = req.body;

    // Persist the order before contacting Pesapal so we have an id to pass.
    const order = await prisma.order.create({
      data: {
        buyerId:         req.user.id,
        vendorId,
        totalAmount:     amount,
        deliveryAddress,
        status:          'PENDING',
        // Nested create: each cart item becomes an OrderItem row linked to this order.
        items: { create: items.map(i => ({ productId: i.productId, quantity: i.quantity, price: i.price })) },
      },
      include: { buyer: { select: { name: true, email: true } } },
    });

    // Obtain a valid Pesapal token and register our IPN callback URL.
    const token = await getToken();
    const ipnId = await getIpnId(token);

    // Submit the order to Pesapal. The order.id becomes Pesapal's merchant_reference
    // so we can look up the matching DB record when the callback arrives.
    const clientUrl = process.env.CLIENT_URL || 'http://localhost:5173';
    const { data }  = await axios.post(
      `${BASE}/Transactions/SubmitOrderRequest`,
      {
        id:               order.id,
        currency:         'UGX',
        amount,
        description:      'Modern Kikubo order',
        callback_url:     `${clientUrl}/payment/callback`,
        notification_id:  ipnId,
        billing_address: {
          phone_number:  phone,
          email_address: order.buyer.email || 'buyer@modernkikubo.com',
          first_name:    order.buyer.name?.split(' ')[0] || 'Buyer',
          last_name:     order.buyer.name?.split(' ')[1] || '',
        },
      },
      { headers: { ...HEADERS, Authorization: `Bearer ${token}` } }
    );

    // Record a PENDING payment so we can track the Pesapal tracking id later.
    await prisma.payment.create({
      data: {
        orderId:   order.id,
        amount,
        method:    network?.toUpperCase() === 'AIRTEL' ? 'AIRTEL' : 'MTN',
        status:    'PENDING',
        reference: data.order_tracking_id, // Pesapal's unique id for this transaction
      },
    });

    res.json({ redirect_url: data.redirect_url, orderId: order.id });
  } catch (err) {
    // Prefer Pesapal's error message when available; fall back to the axios error.
    const msg = err.response?.data?.message || err.message;
    res.status(500).json({ error: msg });
  }
});

// GET /api/payments/verify/:orderTrackingId
// Step 3 of the payment flow. The frontend calls this after Pesapal redirects
// the buyer back to /payment/callback. We ask Pesapal for the definitive
// transaction status and update our Order and Payment records accordingly.
router.get('/verify/:orderTrackingId', auth, async (req, res) => {
  try {
    const token       = await getToken();
    const { data }    = await axios.get(
      `${BASE}/Transactions/GetTransactionStatus?orderTrackingId=${req.params.orderTrackingId}`,
      { headers: { ...HEADERS, Authorization: `Bearer ${token}` } }
    );

    if (data.payment_status_description === 'Completed') {
      // Mark payment as successful and promote the order to PAID status.
      await prisma.payment.updateMany({
        where: { reference: req.params.orderTrackingId },
        data:  { status: 'SUCCESS' },
      });
      await prisma.order.updateMany({
        where: { payment: { reference: req.params.orderTrackingId } },
        data:  { status: 'PAID' },
      });
      return res.json({ status: 'successful' });
    }

    if (data.payment_status_description === 'Failed') {
      await prisma.payment.updateMany({
        where: { reference: req.params.orderTrackingId },
        data:  { status: 'FAILED' },
      });
      return res.json({ status: 'failed' });
    }

    // Any other status (e.g. 'Pending') — buyer may still complete payment.
    res.json({ status: 'pending' });
  } catch (err) {
    const msg = err.response?.data?.message || err.message;
    res.status(500).json({ error: msg });
  }
});

module.exports = router;
