const router  = require('express').Router();
const axios   = require('axios');
const { PrismaClient } = require('@prisma/client');
const auth    = require('../middleware/auth');

const prisma  = new PrismaClient();
const BASE    = 'https://cybqa.pesapal.com/pesapalv3/api';
const HEADERS = { 'Content-Type': 'application/json', Accept: 'application/json' };

// In-memory cache for token and IPN id (fine for a single server process)
let _token = null, _tokenExpiry = 0, _ipnId = null;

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

async function getIpnId(token) {
  if (_ipnId) return _ipnId;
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
// Creates order, submits to Pesapal, returns redirect_url
router.post('/initiate', auth, async (req, res) => {
  try {
    const { phone, network, amount, vendorId, deliveryAddress, items } = req.body;

    // Create the order first
    const order = await prisma.order.create({
      data: {
        buyerId:         req.user.id,
        vendorId,
        totalAmount:     amount,
        deliveryAddress,
        status:          'PENDING',
        items: { create: items.map(i => ({ productId: i.productId, quantity: i.quantity, price: i.price })) },
      },
      include: { buyer: { select: { name: true, email: true } } },
    });

    // Get Pesapal token + IPN id
    const token = await getToken();
    const ipnId = await getIpnId(token);

    // Submit order to Pesapal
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

    // Create pending payment record
    await prisma.payment.create({
      data: {
        orderId:   order.id,
        amount,
        method:    network?.toUpperCase() === 'AIRTEL' ? 'AIRTEL' : 'MTN',
        status:    'PENDING',
        reference: data.order_tracking_id,
      },
    });

    res.json({ redirect_url: data.redirect_url, orderId: order.id });
  } catch (err) {
    const msg = err.response?.data?.message || err.message;
    res.status(500).json({ error: msg });
  }
});

// GET /api/payments/verify/:orderTrackingId
// Called by frontend after Pesapal redirects back
router.get('/verify/:orderTrackingId', auth, async (req, res) => {
  try {
    const token       = await getToken();
    const { data }    = await axios.get(
      `${BASE}/Transactions/GetTransactionStatus?orderTrackingId=${req.params.orderTrackingId}`,
      { headers: { ...HEADERS, Authorization: `Bearer ${token}` } }
    );

    if (data.payment_status_description === 'Completed') {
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

    res.json({ status: 'pending' });
  } catch (err) {
    const msg = err.response?.data?.message || err.message;
    res.status(500).json({ error: msg });
  }
});

module.exports = router;
