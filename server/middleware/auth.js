// auth.js — JWT authentication middleware
// Protects routes by verifying the Bearer token in every request.
// Usage: app.use('/api/protected', require('./middleware/auth'), handler)

const jwt = require('jsonwebtoken');

// Express middleware that extracts and verifies the JWT from the
// Authorization header before the route handler runs.
module.exports = (req, res, next) => {
  // The client sends: "Authorization: Bearer <token>"
  // split(' ')[1] picks the token part after the space.
  const token = req.headers.authorization?.split(' ')[1];
  if (!token) return res.status(401).json({ message: 'No token provided' });

  try {
    // jwt.verify throws if the token is expired, tampered, or signed
    // with a different secret — the catch block handles all those cases.
    req.user = jwt.verify(token, process.env.JWT_SECRET);
    next(); // token is valid — pass control to the route handler
  } catch {
    res.status(401).json({ message: 'Invalid token' });
  }
};
