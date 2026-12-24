// Top navigation bar; its links depend on who is logged in.

import { Link, useNavigate, useLocation } from 'react-router-dom';
import { useAuth } from '../context/AuthContext';
import './Navbar.css';

const DASHBOARD_PATHS = ['/vendor', '/orders', '/boda'];
const ADMIN_URL = import.meta.env.VITE_ADMIN_URL || 'http://localhost:8080';

export default function Navbar() {
  const { user, logout } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();

  if (DASHBOARD_PATHS.some(p => location.pathname.startsWith(p))) return null;

  const handleLogout = () => { logout(); navigate('/'); };

  // Each role has its own dashboard.
  const dashboardLink = () => {
    if (user?.role === 'VENDOR') return '/vendor';
    if (user?.role === 'BODA')   return '/boda';
    return '/orders';
  };

  return (
    <nav className="navbar">
      <Link to="/" className="navbar-logo">
        <span className="logo-dot" />
        Modern Kikubo
      </Link>

      <div className="navbar-links">
        <Link to="/category/WOMEN">Women</Link>
        <Link to="/category/MEN">Men</Link>
        <Link to="/category/CHILDREN">Children</Link>
        <Link to="/category/SPORTS">Sports</Link>
      </div>

      <div className="navbar-actions">
        {user ? (
          <>
            {user.role === 'ADMIN'
              ? <a href={ADMIN_URL} className="btn-outline">Admin Panel</a>
              : <Link to={dashboardLink()} className="btn-outline">Dashboard</Link>}
            <button className="btn-dark" onClick={handleLogout}>Sign out</button>
          </>
        ) : (
          <>
            <Link to="/login" className="btn-outline">Sign in</Link>
            <Link to="/register" className="btn-dark">Start selling →</Link>
          </>
        )}
      </div>
    </nav>
  );
}
