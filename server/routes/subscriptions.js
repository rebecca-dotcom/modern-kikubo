// routes/subscriptions.js — Vendor subscription management
//
// Vendors must hold an active subscription for their products to appear in
// the marketplace. When a vendor pays, their shop is activated immediately.
// The three plans differ only in duration and price; features are identical.

const router = require('express').Router();
const { PrismaClient } = require('@prisma/client');
const auth = require('../middleware/auth');
const roles = require('../middleware/roles');

const prisma = new PrismaClient();

// Plan definitions — amounts in UGX, duration in days.
// These values must match the PLANS constant displayed in VendorDashboard.jsx.
const PLANS = {
  MONTHLY:   { amount: 15000,  days: 30  },
  QUARTERLY: { amount: 40000,  days: 90  },
  YEARLY:    { amount: 120000, days: 365 },
};

// POST /api/subscriptions/pay
// Only authenticated VENDORs may call this route.
// In production this would trigger a real Mobile Money charge; currently the
// subscription is activated immediately (sandbox / demo behaviour).
router.post('/pay', auth, roles('VENDOR'), async (req, res) => {
  try {
    const { plan, phone, provider } = req.body;

    // Validate the plan key before doing any database work.
    if (!PLANS[plan]) return res.status(400).json({ error: 'Invalid plan' });
    if (!phone || !provider) return res.status(400).json({ error: 'Phone and provider required' });

    // Look up the Vendor record linked to the authenticated user.
    const vendor = await prisma.vendor.findUnique({ where: { userId: req.user.id } });
    if (!vendor) return res.status(404).json({ error: 'Vendor not found' });

    const { amount, days } = PLANS[plan];

    // Calculate the expiry timestamp from now (milliseconds → Date).
    const expiresAt = new Date(Date.now() + days * 24 * 60 * 60 * 1000);

    // A vendor can only have one active subscription at a time.
    // Expire the old one before creating the new one to avoid overlap.
    await prisma.subscription.updateMany({
      where: { vendorId: vendor.id, status: 'ACTIVE' },
      data: { status: 'EXPIRED' },
    });

    // Create the new subscription record — status is set to ACTIVE immediately.
    const sub = await prisma.subscription.create({
      data: { vendorId: vendor.id, amount, expiresAt, status: 'ACTIVE', plan },
    });

    // Flip the vendor's isActive flag so their products appear in the marketplace.
    await prisma.vendor.update({
      where: { id: vendor.id },
      data: { isActive: true },
    });

    res.json({ success: true, subscription: sub });
  } catch (err) {
    res.status(500).json({ error: err.message });
  }
});

module.exports = router;
