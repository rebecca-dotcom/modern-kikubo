// routes/auth.js — Authentication routes
// Handles user registration, login, and fetching the current user's profile.
// All tokens expire after 7 days; the client stores the token in localStorage
// and sends it as "Authorization: Bearer <token>" on every protected request.

const router = require('express').Router();
const bcrypt = require('bcryptjs');
const jwt = require('jsonwebtoken');
const { PrismaClient } = require('@prisma/client');

const prisma = new PrismaClient();

// Helper — creates a signed JWT containing only the user's id and role.
// Keeping the payload minimal avoids exposing sensitive data in the token.
const sign = (user) =>
  jwt.sign({ id: user.id, role: user.role }, process.env.JWT_SECRET, { expiresIn: '7d' });

// POST /api/auth/register
// Creates a new account. Defaults to BUYER if no role is supplied.
// bcrypt cost factor 10 is a standard balance between security and speed.
router.post('/register', async (req, res) => {
  const { name, email, phone, password, role } = req.body;
  try {
    const hash = await bcrypt.hash(password, 10); // hash password before storing
    const user = await prisma.user.create({
      data: { name, email, phone, password: hash, role: role || 'BUYER' },
    });
    // Return the token immediately so the user is logged in right after sign-up.
    res.status(201).json({ token: sign(user), user: { id: user.id, name: user.name, role: user.role } });
  } catch (err) {
    // Prisma throws a unique-constraint error if the email is already taken.
    res.status(400).json({ message: err.message });
  }
});

// POST /api/auth/login
// Verifies credentials and returns a fresh token.
router.post('/login', async (req, res) => {
  const { email, password } = req.body;
  try {
    const user = await prisma.user.findUnique({ where: { email } });
    // bcrypt.compare checks the plain-text password against the stored hash.
    // The same error message is returned whether the email or password is wrong
    // to prevent attackers from learning which one failed (credential enumeration).
    if (!user || !(await bcrypt.compare(password, user.password)))
      return res.status(401).json({ message: 'Invalid credentials' });
    res.json({ token: sign(user), user: { id: user.id, name: user.name, role: user.role } });
  } catch (err) {
    res.status(500).json({ message: err.message });
  }
});

// GET /api/auth/me — returns the authenticated user's own profile.
// Protected by the auth middleware; req.user.id comes from the verified JWT.
// The `select` clause explicitly excludes the password hash from the response.
router.get('/me', require('../middleware/auth'), async (req, res) => {
  const user = await prisma.user.findUnique({
    where: { id: req.user.id },
    select: { id: true, name: true, email: true, phone: true, role: true },
  });
  res.json(user);
});

module.exports = router;
