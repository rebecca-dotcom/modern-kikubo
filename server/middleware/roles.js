// roles.js — Role-Based Access Control (RBAC) middleware
// Must be used AFTER the auth middleware (which sets req.user).
// Usage: router.post('/admin/action', auth, roles('ADMIN'), handler)
//        router.get('/vendor/stats', auth, roles('VENDOR', 'ADMIN'), handler)

// Returns a middleware that checks whether the authenticated user's
// role is in the allowed list passed to roles().
module.exports = (...roles) => (req, res, next) => {
  // req.user is set by the auth middleware; role is embedded in the JWT payload.
  if (!roles.includes(req.user.role)) {
    // 403 Forbidden — the user is authenticated but not authorised.
    return res.status(403).json({ message: 'Access denied' });
  }
  next();
};
