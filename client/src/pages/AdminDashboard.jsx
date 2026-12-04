import { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import api from '../api';
import DashboardLayout from '../components/DashboardLayout';
import './Dashboard.css';

// ── helpers ──────────────────────────────────────────────────────────────────
function fmt(n) { return Number(n || 0).toLocaleString(); }
function fmtDate(d) {
  if (!d) return '—';
  return new Date(d).toLocaleDateString('en-UG', { day: 'numeric', month: 'short', year: 'numeric' });
}
function csvDownload(filename, rows, cols) {
  const lines = [
    cols.join(','),
    ...rows.map(r => cols.map(c => `"${String(r[c] ?? '').replace(/"/g, '""')}"`).join(',')),
  ];
  const a = document.createElement('a');
  a.href = URL.createObjectURL(new Blob([lines.join('\n')], { type: 'text/csv' }));
  a.download = filename;
  a.click();
}

const PILL = {
  PENDING:   'pill-pending',
  PAID:      'pill-paid',
  PREPARING: 'pill-preparing',
  PICKED_UP: 'pill-picked-up',
  DELIVERED: 'pill-delivered',
  CANCELLED: 'pill-cancelled',
  ACTIVE:    'pill-paid',
  EXPIRED:   'pill-cancelled',
  SUCCESS:   'pill-paid',
  FAILED:    'pill-cancelled',
};

const PAGE_SIZE = 25;

// ── StatCard ─────────────────────────────────────────────────────────────────
function StatCard({ icon, num, label, accent, small, onClick }) {
  return (
    <div
      className={`stat-card${accent ? ' stat-card-accent' : ''}${onClick ? ' stat-card-link' : ''}`}
      onClick={onClick}
      style={onClick ? { cursor: 'pointer' } : undefined}
    >
      <span className="stat-icon">{icon}</span>
      <p className={`stat-num${small ? ' stat-num-sm' : ''}`}>{num}</p>
      <p className="stat-label">{label}</p>
    </div>
  );
}

const MONTHS = ['Jan','Feb','Mar','Apr','May','Jun','Jul','Aug','Sep','Oct','Nov','Dec'];
function monthLabel(ym) {
  // ym is "2024-03" → "Mar"
  const n = parseInt(ym.slice(5), 10);
  return MONTHS[(n - 1) % 12] || ym.slice(5);
}

// ── Revenue bar chart (monthly subscription revenue) ─────────────────────────
function RevenueChart({ data }) {
  const max = Math.max(...data.map(d => Number(d.amount)), 1);
  const W = 700, H = 220;
  const PAD = { top: 24, right: 16, bottom: 54, left: 62 };
  const iw = W - PAD.left - PAD.right;
  const ih = H - PAD.top - PAD.bottom;
  const bw = Math.floor(iw / (data.length || 1));
  const gap = 12;
  const gridLines = [0, 0.25, 0.5, 0.75, 1];
  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: '100%', display: 'block', fontFamily: 'inherit' }}>
      {gridLines.map((f, i) => {
        const y = PAD.top + ih * (1 - f);
        return (
          <g key={i}>
            <line x1={PAD.left} x2={PAD.left + iw} y1={y} y2={y}
              stroke={i === 0 ? '#ccc' : '#eee'} strokeWidth="1" />
            <text x={PAD.left - 6} y={y + 4} textAnchor="end" fontSize="9" fill="#aaa">
              {f > 0 ? (max * f >= 1000 ? `${Math.round(max * f / 1000)}k` : `${Math.round(max * f)}`) : '0'}
            </text>
          </g>
        );
      })}
      {data.map((d, i) => {
        const h = Math.max(2, (Number(d.amount) / max) * ih);
        const x = PAD.left + i * bw + gap / 2;
        const y = PAD.top + ih - h;
        const w = bw - gap;
        return (
          <g key={d.month}>
            <rect x={x} y={y} width={w} height={h} rx="4" fill="#2F7D5B" opacity="0.85" />
            <text x={x + w / 2} y={y - 5} textAnchor="middle" fontSize="8" fill="#2F7D5B" fontWeight="700">
              {Number(d.amount) >= 1000 ? `${Math.round(Number(d.amount) / 1000)}k` : d.amount}
            </text>
            <text x={x + w / 2} y={H - PAD.bottom + 15} textAnchor="middle" fontSize="10" fill="#555">
              {monthLabel(d.month)}
            </text>
            <text x={x + w / 2} y={H - PAD.bottom + 27} textAnchor="middle" fontSize="9" fill="#aaa">
              {d.month.slice(0, 4)}
            </text>
          </g>
        );
      })}
      <text x={12} y={PAD.top + ih / 2} textAnchor="middle" fontSize="9" fill="#aaa"
        transform={`rotate(-90, 12, ${PAD.top + ih / 2})`}>UGX</text>
    </svg>
  );
}

// ── Orders by status bar chart ────────────────────────────────────────────────
function OrdersStatusChart({ orders }) {
  const statuses = ['PENDING', 'PAID', 'PREPARING', 'PICKED_UP', 'DELIVERED', 'CANCELLED'];
  const colors   = { PENDING:'#c07000', PAID:'#2F7D5B', PREPARING:'#0055cc', PICKED_UP:'#7b2cbf', DELIVERED:'#1a6b3a', CANCELLED:'#c00' };
  const counts   = statuses.map(s => ({ s, n: orders.filter(o => o.status === s).length }));
  const max      = Math.max(...counts.map(c => c.n), 1);
  const W = 700, H = 200;
  const PAD = { top: 14, right: 16, bottom: 44, left: 34 };
  const iw = W - PAD.left - PAD.right;
  const ih = H - PAD.top - PAD.bottom;
  const bw = Math.floor(iw / statuses.length);
  const gap = 14;
  return (
    <div>
      <svg viewBox={`0 0 ${W} ${H}`} style={{ width: '100%', display: 'block', fontFamily: 'inherit' }}>
        {[0, 0.5, 1].map((f, i) => {
          const y = PAD.top + ih * (1 - f);
          return <line key={i} x1={PAD.left} x2={PAD.left + iw} y1={y} y2={y} stroke="#eee" strokeWidth="1" />;
        })}
        {counts.map(({ s, n }, i) => {
          const h = max === 0 ? 0 : Math.max(2, (n / max) * ih);
          const x = PAD.left + i * bw + gap / 2;
          const y = PAD.top + ih - h;
          const w = bw - gap;
          return (
            <g key={s}>
              <rect x={x} y={y} width={w} height={h} rx="3" fill={colors[s]} opacity="0.9" />
              {n > 0 && <text x={x + w / 2} y={y - 4} textAnchor="middle" fontSize="10" fill="#444">{n}</text>}
              <text x={x + w / 2} y={H - PAD.bottom + 14} textAnchor="middle" fontSize="8" fill="#777">
                {s.replace('_', ' ')}
              </text>
            </g>
          );
        })}
      </svg>
      <div style={{ display: 'flex', flexWrap: 'wrap', gap: '.5rem', marginTop: '.5rem' }}>
        {counts.map(({ s, n }) => (
          <span key={s} style={{ display: 'flex', alignItems: 'center', gap: '.3rem', fontSize: '.78rem', color: '#555' }}>
            <span style={{ width: 10, height: 10, borderRadius: 2, background: colors[s], display: 'inline-block' }} />
            {s.replace('_', ' ')}: <strong>{n}</strong>
          </span>
        ))}
      </div>
    </div>
  );
}

// ── Pagination controls ─────────────────────────────────────────────────────
function Pagination({ page, total, perPage, onChange }) {
  const pages = Math.max(1, Math.ceil(total / perPage));
  if (pages <= 1) return null;
  return (
    <div className="admin-pagination">
      <button className="page-btn" disabled={page <= 1} onClick={() => onChange(page - 1)}>&#8592; Prev</button>
      <span className="page-info">Page {page} of {pages} &middot; {total} total</span>
      <button className="page-btn" disabled={page >= pages} onClick={() => onChange(page + 1)}>Next &#8594;</button>
    </div>
  );
}

// ── Main dashboard ────────────────────────────────────────────────────────────
export default function AdminDashboard() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tab = searchParams.get('tab') || 'overview';
  function setTab(t) { setSearchParams(t === 'overview' ? {} : { tab: t }); }

  const [stats,    setStats]    = useState(null);
  const [vendors,  setVendors]  = useState([]);
  const [orders,   setOrders]   = useState([]);
  const [bodas,    setBodas]    = useState([]);
  const [subs,     setSubs]     = useState([]);
  const [payments, setPayments] = useState([]);
  const [users,    setUsers]    = useState([]);
  const [products, setProducts] = useState([]);
  const [loading,  setLoading]  = useState(true);
  const [updating, setUpdating] = useState(null);
  const [error,    setError]    = useState('');

  const [orderFilter,   setOrderFilter]   = useState('ALL');
  const [vendorSearch,  setVendorSearch]  = useState('');
  const [subFilter,     setSubFilter]     = useState('ALL');
  const [userRole,      setUserRole]      = useState('ALL');
  const [userSearch,    setUserSearch]    = useState('');
  const [productSearch, setProductSearch] = useState('');
  const [productAvail,  setProductAvail]  = useState('ALL');

  const [selectedOrder, setSelectedOrder] = useState(null);
  const [showRegRider,  setShowRegRider]  = useState(false);
  const [riderForm,     setRiderForm]     = useState({ name: '', email: '', phone: '', password: '', plateNo: '' });
  const [riderFormErr,  setRiderFormErr]  = useState('');
  const [wsLive,        setWsLive]        = useState(false);

  const [orderPage,   setOrderPage]   = useState(1);
  const [vendorPage,  setVendorPage]  = useState(1);
  const [subPage,     setSubPage]     = useState(1);
  const [payPage,     setPayPage]     = useState(1);
  const [userPage,    setUserPage]    = useState(1);
  const [productPage, setProductPage] = useState(1);

  function reload() {
    setLoading(true); setError('');
    Promise.all([
      api.get('/admin/stats').then(r => setStats(r.data)).catch(() => setStats({})),
      api.get('/admin/vendors').then(r => setVendors(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/orders').then(r => setOrders(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/bodas').then(r => setBodas(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/subscriptions').then(r => setSubs(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/payments').then(r => setPayments(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/users').then(r => setUsers(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/products').then(r => setProducts(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
    ]).finally(() => setLoading(false));
  }
  useEffect(() => { reload(); }, []);

  useEffect(() => {
    const base = (import.meta.env.VITE_API_URL || 'http://localhost:5000/api')
      .replace(/\/api$/, '').replace(/^http/, 'ws');
    const ws = new WebSocket(`${base}/ws`);
    ws.onopen    = () => setWsLive(true);
    ws.onclose   = () => setWsLive(false);
    ws.onerror   = () => setWsLive(false);
    ws.onmessage = (e) => {
      try {
        const msg = JSON.parse(e.data);
        if (msg.type === 'order_update' || msg.type === 'delivery_update') reload();
      } catch (_) {}
    };
    return () => ws.close();
  }, []);

  async function registerRider(e) {
    e.preventDefault();
    setRiderFormErr('');
    try {
      await api.post('/admin/bodas', {
        name:     riderForm.name,
        email:    riderForm.email,
        phone:    riderForm.phone || null,
        password: riderForm.password,
        plate_no: riderForm.plateNo,
      });
      setShowRegRider(false);
      setRiderForm({ name: '', email: '', phone: '', password: '', plateNo: '' });
      const r = await api.get('/admin/bodas');
      setBodas(Array.isArray(r.data) ? r.data : []);
    } catch (err) {
      setRiderFormErr(err.response?.data?.error || 'Registration failed');
    }
  }

  async function toggleVendor(id, current) {
    setUpdating(id);
    try {
      await api.patch(`/admin/vendors/${id}/activate`, { is_active: !current });
      const r = await api.get('/admin/vendors');
      setVendors(Array.isArray(r.data) ? r.data : []);
    } catch (e) { alert(e.response?.data?.error || 'Failed'); }
    finally { setUpdating(null); }
  }

  async function toggleBoda(id, current) {
    setUpdating(id);
    try {
      await api.patch(`/admin/bodas/${id}/activate`, { is_active: !current });
      const r = await api.get('/admin/bodas');
      setBodas(Array.isArray(r.data) ? r.data : []);
    } catch (e) { alert(e.response?.data?.error || 'Failed'); }
    finally { setUpdating(null); }
  }

  async function toggleProduct(id) {
    setUpdating(id);
    try {
      await api.patch(`/admin/products/${id}/toggle`);
      const r = await api.get('/admin/products');
      setProducts(Array.isArray(r.data) ? r.data : []);
    } catch (e) { alert(e.response?.data?.error || 'Failed'); }
    finally { setUpdating(null); }
  }

  async function assignBoda(orderId, bodaId) {
    try {
      await api.patch(`/delivery/${orderId}/assign`, { boda_id: bodaId });
      const r = await api.get('/admin/orders');
      setOrders(Array.isArray(r.data) ? r.data : []);
    } catch (e) { alert(e.response?.data?.error || 'Failed to assign rider'); }
  }

  const filteredOrders  = orderFilter  === 'ALL' ? orders  : orders.filter(o => o.status === orderFilter);
  const filteredVendors = vendorSearch
    ? vendors.filter(v =>
        v.shopName?.toLowerCase().includes(vendorSearch.toLowerCase()) ||
        v.user?.name?.toLowerCase().includes(vendorSearch.toLowerCase()))
    : vendors;
  const filteredSubs = subFilter === 'ALL' ? subs : subs.filter(s => s.status === subFilter);
  const filteredUsers = users.filter(u => {
    const roleOk = userRole === 'ALL' || u.role === userRole;
    const q = userSearch.toLowerCase();
    const nameOk = !q || u.name?.toLowerCase().includes(q) || u.email?.toLowerCase().includes(q);
    return roleOk && nameOk;
  });
  const filteredProducts = products.filter(p => {
    const q = productSearch.toLowerCase();
    const titleOk = !q || p.title?.toLowerCase().includes(q);
    const availOk = productAvail === 'ALL' || (productAvail === 'AVAILABLE' ? p.isAvailable : !p.isAvailable);
    return titleOk && availOk;
  });

  const pagedOrders   = filteredOrders.slice((orderPage - 1) * PAGE_SIZE, orderPage * PAGE_SIZE);
  const pagedVendors  = filteredVendors.slice((vendorPage - 1) * PAGE_SIZE, vendorPage * PAGE_SIZE);
  const pagedSubs     = filteredSubs.slice((subPage - 1) * PAGE_SIZE, subPage * PAGE_SIZE);
  const pagedPayments = payments.slice((payPage - 1) * PAGE_SIZE, payPage * PAGE_SIZE);
  const pagedUsers    = filteredUsers.slice((userPage - 1) * PAGE_SIZE, userPage * PAGE_SIZE);
  const pagedProducts = filteredProducts.slice((productPage - 1) * PAGE_SIZE, productPage * PAGE_SIZE);

  if (loading) return (
    <DashboardLayout title="Admin Dashboard">
      <p className="dash-loading">Loading dashboard data...</p>
    </DashboardLayout>
  );

  return (
    <DashboardLayout title="Admin Dashboard">
    <div className="dashboard">

      <div style={{ display: 'flex', justifyContent: 'flex-end', marginBottom: '.5rem' }}>
        <span className={`ws-live-dot ${wsLive ? 'ws-live' : 'ws-offline'}`}>
          {wsLive ? '● Live' : '○ Offline'}
        </span>
      </div>

      {/* ── OVERVIEW ─────────────────────────────────────────────────────── */}
      {tab === 'overview' && (
        <div>
          {error && <div className="dash-error">{error}</div>}
          <div className="dash-stats admin-stats-6">
            <StatCard icon="👥" num={stats?.total_users ?? 0} label="Total Users"
              onClick={() => setTab('users')} />
            <StatCard icon="🏪" num={stats?.vendors      ?? 0} label="Vendors"
              onClick={() => setTab('vendors')} />
            <StatCard icon="🛒" num={stats?.buyers       ?? 0} label="Buyers" />
            <StatCard icon="🛵" num={stats?.boda_count   ?? 0} label="Boda Riders"
              onClick={() => setTab('riders')} />
            <StatCard icon="📦" num={stats?.orders       ?? 0} label="Total Orders"
              onClick={() => setTab('orders')} />
            <StatCard icon="⭐" num={stats?.active_subs  ?? 0} label="Active Subs" accent
              onClick={() => setTab('subscriptions')} />
          </div>

          <section style={{ marginTop: '2.25rem' }}>
            <h2 className="dash-section-title">Subscription Revenue</h2>
            <div className="dash-stats admin-stats-4" style={{ marginBottom: 0 }}>
              <StatCard icon="💰" num={`UGX ${fmt(stats?.sub_revenue_total)}`}     label="All-time"      small />
              <StatCard icon="📅" num={`UGX ${fmt(stats?.sub_revenue_monthly)}`}   label="This Month"    small />
              <StatCard icon="📆" num={`UGX ${fmt(stats?.sub_revenue_quarterly)}`} label="Last 90 Days"  small />
              <StatCard icon="🗓️" num={`UGX ${fmt(stats?.sub_revenue_yearly)}`}    label="Last 365 Days" small />
            </div>
          </section>

          <section style={{ marginTop: '2.25rem' }}>
            <h2 className="dash-section-title">Monthly Revenue (last 6 months)</h2>
            <div className="admin-chart-card">
              {stats?.monthly_chart?.length > 0
                ? <RevenueChart data={stats.monthly_chart} />
                : <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', minHeight: 120 }}>
                    <p className="dash-empty" style={{ margin: 0 }}>No subscription revenue recorded yet.</p>
                  </div>}
            </div>
          </section>

          <section style={{ marginTop: '2.25rem' }}>
            <h2 className="dash-section-title">Orders by Status</h2>
            <div className="admin-chart-card">
              {orders.length > 0
                ? <OrdersStatusChart orders={orders} />
                : <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', minHeight: 100 }}>
                    <p className="dash-empty" style={{ margin: 0 }}>No orders placed yet.</p>
                  </div>}
            </div>
          </section>

          <section style={{ marginTop: '2.25rem' }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', marginBottom: '1rem' }}>
              <h2 className="dash-section-title" style={{ margin: 0 }}>Recent Orders</h2>
              {orders.length > 0 && (
                <button className="admin-btn-view" onClick={() => setTab('orders')}>
                  View all {orders.length} →
                </button>
              )}
            </div>
            {orders.length === 0
              ? <div className="orders-empty-state"><span className="orders-empty-icon">📭</span><p className="orders-empty-title">No orders yet</p></div>
              : (
                <div className="admin-table-wrap">
                  <table className="admin-table">
                    <thead><tr><th>ID</th><th>Buyer</th><th>Vendor</th><th>Amount</th><th>Payment</th><th>Status</th><th>Date</th><th></th></tr></thead>
                    <tbody>
                      {orders.slice(0, 5).map(o => (
                        <tr key={o.id}>
                          <td className="mono">#{o.id.slice(-6).toUpperCase()}</td>
                          <td>{o.buyer?.name || '—'}</td>
                          <td>{o.vendor?.shopName || '—'}</td>
                          <td style={{ whiteSpace: 'nowrap' }}>UGX {fmt(o.totalAmount)}</td>
                          <td>{o.payment
                            ? <span className={`order-status-pill ${PILL[o.payment.status] || 'pill-pending'}`}>{o.payment.status}</span>
                            : <span className="admin-muted">—</span>}
                          </td>
                          <td><span className={`order-status-pill ${PILL[o.status] || 'pill-pending'}`}>{o.status?.replace('_', ' ')}</span></td>
                          <td style={{ whiteSpace: 'nowrap' }}>{fmtDate(o.createdAt)}</td>
                          <td><button className="admin-btn-view" onClick={() => setSelectedOrder(o)}>View</button></td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
          </section>
        </div>
      )}

      {/* ── ORDERS ───────────────────────────────────────────────────────── */}
      {tab === 'orders' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Orders ({filteredOrders.length})</h2>
            <div className="admin-toolbar-right">
              <select className="admin-select" value={orderFilter} onChange={e => { setOrderFilter(e.target.value); setOrderPage(1); }}>
                <option value="ALL">All statuses</option>
                {['PENDING','PAID','PREPARING','PICKED_UP','DELIVERED','CANCELLED'].map(s =>
                  <option key={s} value={s}>{s.replace('_', ' ')}</option>)}
              </select>
              <button className="btn-dark admin-export-btn"
                onClick={() => csvDownload('orders.csv', filteredOrders,
                  ['id','status','totalAmount','deliveryAddress','createdAt'])}>
                Export CSV
              </button>
            </div>
          </div>

          {filteredOrders.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">📭</span><p className="orders-empty-title">No orders match this filter</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr>
                    <th>Order ID</th><th>Buyer</th><th>Vendor</th><th>Amount</th>
                    <th>Payment</th><th>Status</th><th>Rider</th><th>Date</th><th></th>
                  </tr></thead>
                  <tbody>
                    {pagedOrders.map(o => (
                      <tr key={o.id}>
                        <td className="mono">#{o.id.slice(-6).toUpperCase()}</td>
                        <td>
                          <span style={{ fontWeight: 600 }}>{o.buyer?.name || '—'}</span>
                          <br /><span className="admin-sub-text">{o.buyer?.email}</span>
                        </td>
                        <td>{o.vendor?.shopName || '—'}</td>
                        <td>UGX {fmt(o.totalAmount)}</td>
                        <td>{o.payment
                          ? <span className={`order-status-pill ${PILL[o.payment.status] || 'pill-pending'}`}>{o.payment.status}</span>
                          : <span className="admin-muted">—</span>}
                        </td>
                        <td><span className={`order-status-pill ${PILL[o.status] || 'pill-pending'}`}>{o.status?.replace('_', ' ')}</span></td>
                        <td>
                          {o.boda
                            ? <span>{o.boda.user?.name}<br /><span className="admin-sub-text mono">{o.boda.plateNo}</span></span>
                            : o.status === 'PAID' && bodas.filter(b => b.isActive).length > 0
                              ? (
                                <select className="admin-select admin-select-sm" defaultValue=""
                                  onChange={e => e.target.value && assignBoda(o.id, e.target.value)}>
                                  <option value="" disabled>Assign rider</option>
                                  {bodas.filter(b => b.isActive).map(b =>
                                    <option key={b.id} value={b.id}>{b.user?.name} · {b.plateNo}</option>)}
                                </select>
                              )
                              : <span className="admin-muted">—</span>}
                        </td>
                        <td>{fmtDate(o.createdAt)}</td>
                        <td>
                          <button className="admin-btn-view"
                            onClick={() => setSelectedOrder(o)}>Details</button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          <Pagination page={orderPage} total={filteredOrders.length} perPage={PAGE_SIZE} onChange={setOrderPage} />
        </div>
      )}

      {/* ── VENDORS ──────────────────────────────────────────────────────── */}
      {tab === 'vendors' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Vendors ({filteredVendors.length})</h2>
            <div className="admin-toolbar-right">
              <input className="admin-search" placeholder="Search shops or names…"
                value={vendorSearch} onChange={e => { setVendorSearch(e.target.value); setVendorPage(1); }} />
            </div>
          </div>

          {filteredVendors.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">🏪</span><p className="orders-empty-title">No vendors found</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr>
                    <th>Shop</th><th>Owner</th><th>Location</th>
                    <th>Listings</th><th>Status</th><th>Actions</th>
                  </tr></thead>
                  <tbody>
                    {pagedVendors.map(v => (
                      <tr key={v.id}>
                        <td style={{ fontWeight: 700 }}>{v.shopName}</td>
                        <td>
                          {v.user?.name}<br />
                          <span className="admin-sub-text">{v.user?.email}</span>
                        </td>
                        <td>{v.location}</td>
                        <td>{v.productCount ?? 0}</td>
                        <td><span className={`status-badge ${v.isActive ? 'active' : 'inactive'}`}>{v.isActive ? 'Active' : 'Inactive'}</span></td>
                        <td>
                          <button className="admin-btn-toggle"
                            style={{ background: v.isActive ? '#c00' : '#2F7D5B' }}
                            disabled={updating === v.id}
                            onClick={() => toggleVendor(v.id, v.isActive)}>
                            {updating === v.id ? '…' : v.isActive ? 'Deactivate' : 'Activate'}
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          <Pagination page={vendorPage} total={filteredVendors.length} perPage={PAGE_SIZE} onChange={setVendorPage} />
        </div>
      )}

      {/* ── RIDERS ───────────────────────────────────────────────────────── */}
      {tab === 'riders' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Boda Riders ({bodas.length})</h2>
            <div className="admin-toolbar-right">
              <button className="btn-dark" style={{ padding: '0.5rem 1rem', fontSize: '0.9rem' }}
                onClick={() => setShowRegRider(true)}>+ Register Rider</button>
            </div>
          </div>
          {bodas.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">🛵</span><p className="orders-empty-title">No riders registered</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr>
                    <th>Name</th><th>Phone</th><th>Plate No.</th>
                    <th>Assigned</th><th>Completed</th><th>Status</th><th>Actions</th>
                  </tr></thead>
                  <tbody>
                    {bodas.map(b => {
                      const assigned  = orders.filter(o => o.boda?.plateNo === b.plateNo).length;
                      const completed = orders.filter(o => o.boda?.plateNo === b.plateNo && o.status === 'DELIVERED').length;
                      return (
                        <tr key={b.id}>
                          <td style={{ fontWeight: 700 }}>{b.user?.name}</td>
                          <td>{b.user?.phone || '—'}</td>
                          <td className="mono">{b.plateNo}</td>
                          <td>{assigned}</td>
                          <td>{completed}</td>
                          <td><span className={`status-badge ${b.isActive ? 'active' : 'inactive'}`}>{b.isActive ? 'Active' : 'Inactive'}</span></td>
                          <td>
                            <button className="admin-btn-toggle"
                              style={{ background: b.isActive ? '#c00' : '#2F7D5B' }}
                              disabled={updating === b.id}
                              onClick={() => toggleBoda(b.id, b.isActive)}>
                              {updating === b.id ? '…' : b.isActive ? 'Deactivate' : 'Activate'}
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
        </div>
      )}

      {/* ── SUBSCRIPTIONS ────────────────────────────────────────────────── */}
      {tab === 'subscriptions' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Subscriptions ({filteredSubs.length})</h2>
            <div className="admin-toolbar-right">
              <select className="admin-select" value={subFilter} onChange={e => { setSubFilter(e.target.value); setSubPage(1); }}>
                <option value="ALL">All statuses</option>
                <option value="ACTIVE">Active</option>
                <option value="EXPIRED">Expired</option>
                <option value="PENDING">Pending</option>
              </select>
              <button className="btn-dark admin-export-btn"
                onClick={() => csvDownload('subscriptions.csv', filteredSubs,
                  ['id','plan','status','amount','paidAt','expiresAt'])}>
                Export CSV
              </button>
            </div>
          </div>

          {filteredSubs.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">⭐</span><p className="orders-empty-title">No subscriptions found</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr>
                    <th>Vendor</th><th>Owner</th><th>Plan</th>
                    <th>Amount</th><th>Status</th><th>Paid At</th><th>Expires</th>
                  </tr></thead>
                  <tbody>
                    {pagedSubs.map(s => (
                      <tr key={s.id}>
                        <td style={{ fontWeight: 700 }}>{s.vendor?.shopName}</td>
                        <td>{s.vendor?.user?.name}<br /><span className="admin-sub-text">{s.vendor?.user?.email}</span></td>
                        <td>{s.plan}</td>
                        <td>UGX {fmt(s.amount)}</td>
                        <td><span className={`order-status-pill ${PILL[s.status] || 'pill-pending'}`}>{s.status}</span></td>
                        <td>{fmtDate(s.paidAt)}</td>
                        <td>{fmtDate(s.expiresAt)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          <Pagination page={subPage} total={filteredSubs.length} perPage={PAGE_SIZE} onChange={setSubPage} />
        </div>
      )}

      {/* ── PAYMENTS ─────────────────────────────────────────────────────── */}
      {tab === 'payments' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Payments ({payments.length})</h2>
            <div className="admin-toolbar-right">
              <button className="btn-dark admin-export-btn"
                onClick={() => csvDownload('payments.csv', payments,
                  ['id','amount','method','status','reference','createdAt'])}>
                Export CSV
              </button>
            </div>
          </div>

          {payments.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">💳</span><p className="orders-empty-title">No payment records yet</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr>
                    <th>Reference</th><th>Buyer</th><th>Amount</th>
                    <th>Method</th><th>Status</th><th>Date</th>
                  </tr></thead>
                  <tbody>
                    {pagedPayments.map(p => (
                      <tr key={p.id}>
                        <td className="mono">{p.reference ? p.reference.slice(-12) : '—'}</td>
                        <td>{p.buyer?.name}<br /><span className="admin-sub-text">{p.buyer?.email}</span></td>
                        <td>UGX {fmt(p.amount)}</td>
                        <td>{p.method}</td>
                        <td><span className={`order-status-pill ${PILL[p.status] || 'pill-pending'}`}>{p.status}</span></td>
                        <td>{fmtDate(p.createdAt)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          <Pagination page={payPage} total={payments.length} perPage={PAGE_SIZE} onChange={setPayPage} />
        </div>
      )}

      {/* ── USERS ────────────────────────────────────────────────────────── */}
      {tab === 'users' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Users ({filteredUsers.length})</h2>
            <div className="admin-toolbar-right">
              <input className="admin-search" placeholder="Search name or email…"
                value={userSearch} onChange={e => { setUserSearch(e.target.value); setUserPage(1); }} />
              <select className="admin-select" value={userRole}
                onChange={e => { setUserRole(e.target.value); setUserPage(1); }}>
                <option value="ALL">All roles</option>
                <option value="ADMIN">Admin</option>
                <option value="VENDOR">Vendor</option>
                <option value="BUYER">Buyer</option>
                <option value="BODA">Rider</option>
              </select>
            </div>
          </div>
          {filteredUsers.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">👤</span><p className="orders-empty-title">No users found</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr><th>Name</th><th>Email</th><th>Phone</th><th>Role</th></tr></thead>
                  <tbody>
                    {pagedUsers.map(u => (
                      <tr key={u.id}>
                        <td>
                          <span style={{ display: 'inline-flex', alignItems: 'center', gap: '.5rem' }}>
                            <span style={{ width: 28, height: 28, borderRadius: '50%', background: '#2F7D5B', color: '#fff', display: 'flex', alignItems: 'center', justifyContent: 'center', fontSize: '.8rem', fontWeight: 700, flexShrink: 0 }}>
                              {u.name?.[0]?.toUpperCase() || '?'}
                            </span>
                            <strong>{u.name}</strong>
                          </span>
                        </td>
                        <td className="admin-sub-text">{u.email}</td>
                        <td className="admin-sub-text">{u.phone || '—'}</td>
                        <td>
                          <span className={`order-status-pill ${
                            u.role === 'ADMIN' ? 'pill-preparing' :
                            u.role === 'VENDOR' ? 'pill-paid' :
                            u.role === 'BODA'   ? 'pill-picked-up' : 'pill-pending'
                          }`}>{u.role}</span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <Pagination page={userPage} total={filteredUsers.length} perPage={PAGE_SIZE} onChange={setUserPage} />
              </div>
            )}
        </div>
      )}

      {/* ── PRODUCTS ─────────────────────────────────────────────────────── */}
      {tab === 'products' && (
        <div>
          <div className="admin-toolbar">
            <h2 className="dash-section-title" style={{ margin: 0 }}>Products ({filteredProducts.length})</h2>
            <div className="admin-toolbar-right">
              <input className="admin-search" placeholder="Search titles…"
                value={productSearch} onChange={e => { setProductSearch(e.target.value); setProductPage(1); }} />
              <select className="admin-select" value={productAvail}
                onChange={e => { setProductAvail(e.target.value); setProductPage(1); }}>
                <option value="ALL">All listings</option>
                <option value="AVAILABLE">Available</option>
                <option value="HIDDEN">Hidden</option>
              </select>
            </div>
          </div>
          {filteredProducts.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">🛍️</span><p className="orders-empty-title">No products found</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr>
                    <th>Product</th><th>Vendor</th><th>Price</th>
                    <th>Category</th><th>Status</th><th>Date</th><th>Actions</th>
                  </tr></thead>
                  <tbody>
                    {pagedProducts.map(p => (
                      <tr key={p.id}>
                        <td>
                          <span style={{ display: 'flex', alignItems: 'center', gap: '.5rem' }}>
                            {p.photos?.[0]
                              ? <img src={p.photos[0]} alt="" style={{ width: 36, height: 36, objectFit: 'cover', borderRadius: 4, flexShrink: 0 }} />
                              : <span style={{ width: 36, height: 36, background: '#f0f0f0', borderRadius: 4, display: 'flex', alignItems: 'center', justifyContent: 'center', fontSize: '1rem', flexShrink: 0 }}>🛍️</span>}
                            <strong style={{ maxWidth: 160, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{p.title}</strong>
                          </span>
                        </td>
                        <td>{p.vendor?.shopName || '—'}<br /><span className="admin-sub-text">{p.vendor?.user?.name}</span></td>
                        <td>UGX {fmt(p.price)}</td>
                        <td>{p.category || '—'}</td>
                        <td><span className={`status-badge ${p.isAvailable ? 'active' : 'inactive'}`}>{p.isAvailable ? 'Available' : 'Hidden'}</span></td>
                        <td>{fmtDate(p.createdAt)}</td>
                        <td>
                          <button className="admin-btn-toggle"
                            style={{ background: p.isAvailable ? '#c00' : '#2F7D5B' }}
                            disabled={updating === p.id}
                            onClick={() => toggleProduct(p.id)}>
                            {updating === p.id ? '…' : p.isAvailable ? 'Hide' : 'Show'}
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <Pagination page={productPage} total={filteredProducts.length} perPage={PAGE_SIZE} onChange={setProductPage} />
              </div>
            )}
        </div>
      )}

      {/* ── REPORTS ──────────────────────────────────────────────────────── */}
      {tab === 'reports' && (
        <div>
          <h2 className="dash-section-title" style={{ marginTop: 0 }}>Platform Summary</h2>
          <div className="dash-stats admin-stats-4" style={{ marginBottom: '1.5rem' }}>
            <StatCard icon="👤" num={users.length}    label="Registered Users" />
            <StatCard icon="🏪" num={vendors.length}  label="Total Vendors" />
            <StatCard icon="📦" num={orders.length}   label="Total Orders" />
            <StatCard icon="💳" num={payments.length} label="Total Payments" />
          </div>
          <div className="dash-stats admin-stats-4" style={{ marginBottom: '2rem' }}>
            <StatCard icon="🛍️" num={products.length}  label="Total Listings" />
            <StatCard icon="🛵" num={bodas.length}     label="Total Riders" />
            <StatCard icon="⭐" num={subs.length}      label="All Subscriptions" />
            <StatCard icon="💰" num={`UGX ${fmt(stats?.sub_revenue_total)}`} label="Total Revenue" small />
          </div>
          <h2 className="dash-section-title">Export Data</h2>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(200px, 1fr))', gap: '1rem', marginBottom: '2rem' }}>
            {[
              { label: 'Orders CSV', icon: '📦', action: () => csvDownload('orders.csv', orders, ['id','status','totalAmount','deliveryAddress','createdAt']) },
              { label: 'Subscriptions CSV', icon: '⭐', action: () => csvDownload('subscriptions.csv', subs, ['id','plan','status','amount','paidAt','expiresAt']) },
              { label: 'Payments CSV', icon: '💳', action: () => csvDownload('payments.csv', payments, ['id','amount','method','status','reference','createdAt']) },
              { label: 'Users CSV', icon: '👤', action: () => csvDownload('users.csv', users, ['id','name','email','phone','role']) },
              { label: 'Vendors CSV', icon: '🏪', action: () => csvDownload('vendors.csv', vendors.map(v => ({ id: v.id, shop: v.shopName, owner: v.user?.name, email: v.user?.email, active: v.isActive, listings: v.productCount })), ['id','shop','owner','email','active','listings']) },
              { label: 'Riders CSV', icon: '🛵', action: () => csvDownload('riders.csv', bodas.map(b => ({ id: b.id, name: b.user?.name, phone: b.user?.phone, plate: b.plateNo, active: b.isActive })), ['id','name','phone','plate','active']) },
            ].map(({ label, icon, action }) => (
              <button key={label} onClick={action}
                style={{ display: 'flex', alignItems: 'center', gap: '.75rem', padding: '1rem 1.25rem', background: '#fff', border: '1.5px solid #e4e8ef', borderRadius: 10, cursor: 'pointer', fontSize: '.9rem', fontWeight: 600, color: '#333' }}
                onMouseOver={e => e.currentTarget.style.borderColor = '#2F7D5B'}
                onMouseOut={e => e.currentTarget.style.borderColor = '#e4e8ef'}>
                <span style={{ fontSize: '1.4rem' }}>{icon}</span>
                {label}
              </button>
            ))}
          </div>
          <h2 className="dash-section-title">Orders by Status</h2>
          <div className="admin-chart-card">
            {orders.length > 0
              ? <OrdersStatusChart orders={orders} />
              : <p className="dash-empty" style={{ margin: 0 }}>No orders yet.</p>}
          </div>
        </div>
      )}

      {/* ── SETTINGS ─────────────────────────────────────────────────────── */}
      {tab === 'settings' && (
        <div>
          <h2 className="dash-section-title" style={{ marginTop: 0 }}>Platform Settings</h2>
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(260px, 1fr))', gap: '1rem', marginBottom: '2rem' }}>
            {[
              { label: 'Platform Name', value: 'Modern Kikubo Marketplace', icon: '🏪' },
              { label: 'Currency', value: 'UGX (Ugandan Shilling)', icon: '💰' },
              { label: 'Registered Users', value: users.length, icon: '👥' },
              { label: 'Active Vendors', value: vendors.filter(v => v.isActive).length, icon: '✅' },
              { label: 'Active Riders', value: bodas.filter(b => b.isActive).length, icon: '🛵' },
              { label: 'Active Subscriptions', value: subs.filter(s => s.status === 'ACTIVE').length, icon: '⭐' },
            ].map(({ label, value, icon }) => (
              <div key={label} style={{ background: '#fff', border: '1.5px solid #e4e8ef', borderRadius: 10, padding: '1rem 1.25rem' }}>
                <p style={{ fontSize: '.75rem', color: '#8a94a6', fontWeight: 600, textTransform: 'uppercase', letterSpacing: '.5px', marginBottom: '.35rem' }}>{icon} {label}</p>
                <p style={{ fontSize: '1.1rem', fontWeight: 700, color: '#111' }}>{value}</p>
              </div>
            ))}
          </div>
          <h2 className="dash-section-title">Quick Actions</h2>
          <div style={{ display: 'flex', gap: '.75rem', flexWrap: 'wrap' }}>
            {[
              { label: 'Register New Rider', action: () => { setTab('riders'); setShowRegRider(true); } },
              { label: 'View All Orders', action: () => setTab('orders') },
              { label: 'View Vendors', action: () => setTab('vendors') },
              { label: 'Export All Data', action: () => setTab('reports') },
            ].map(({ label, action }) => (
              <button key={label} onClick={action}
                style={{ padding: '.6rem 1.1rem', background: '#2F7D5B', color: '#fff', border: 'none', borderRadius: 8, cursor: 'pointer', fontSize: '.87rem', fontWeight: 600 }}>
                {label}
              </button>
            ))}
          </div>
        </div>
      )}


      {/* ── ORDER DETAIL MODAL ─────────────────────────────────────────── */}
      {selectedOrder && (
        <div className="modal-overlay" onClick={() => setSelectedOrder(null)}>
          <div className="slide-over" onClick={e => e.stopPropagation()}>
            <div className="slide-over-header">
              <h3>Order #{selectedOrder.id.slice(-6).toUpperCase()}</h3>
              <button className="slide-over-close" onClick={() => setSelectedOrder(null)}>✕</button>
            </div>
            <div className="slide-over-body">
              <div className="detail-row"><span>Buyer</span><strong>{selectedOrder.buyer?.name}</strong></div>
              <div className="detail-row"><span>Email</span><span className="admin-sub-text">{selectedOrder.buyer?.email}</span></div>
              <div className="detail-row"><span>Vendor</span><strong>{selectedOrder.vendor?.shopName}</strong></div>
              <div className="detail-row"><span>Amount</span><strong>UGX {fmt(selectedOrder.totalAmount)}</strong></div>
              <div className="detail-row"><span>Delivery Fee</span><span>UGX {fmt(selectedOrder.deliveryFee)}</span></div>
              <div className="detail-row"><span>Address</span><span>{selectedOrder.deliveryAddress}</span></div>
              <div className="detail-row"><span>Status</span>
                <span className={`order-status-pill ${PILL[selectedOrder.status] || 'pill-pending'}`}>
                  {selectedOrder.status?.replace('_', ' ')}
                </span>
              </div>
              {selectedOrder.boda && (
                <div className="detail-row"><span>Rider</span>
                  <span>{selectedOrder.boda.user?.name} · <span className="mono">{selectedOrder.boda.plateNo}</span></span>
                </div>
              )}
              {selectedOrder.payment && (
                <>
                  <div className="detail-row"><span>Payment</span>
                    <span className={`order-status-pill ${PILL[selectedOrder.payment.status] || 'pill-pending'}`}>
                      {selectedOrder.payment.status}
                    </span>
                  </div>
                  <div className="detail-row"><span>Method</span><span>{selectedOrder.payment.method}</span></div>
                  <div className="detail-row"><span>Reference</span><span className="mono admin-sub-text">{selectedOrder.payment.reference || '—'}</span></div>
                </>
              )}
              <div className="detail-row"><span>Date</span><span>{fmtDate(selectedOrder.createdAt)}</span></div>
            </div>
          </div>
        </div>
      )}

      {/* ── REGISTER RIDER MODAL ──────────────────────────────────────── */}
      {showRegRider && (
        <div className="modal-overlay" onClick={() => setShowRegRider(false)}>
          <div className="slide-over" onClick={e => e.stopPropagation()}>
            <div className="slide-over-header">
              <h3>Register Boda Rider</h3>
              <button className="slide-over-close" onClick={() => setShowRegRider(false)}>✕</button>
            </div>
            <div className="slide-over-body">
              <form onSubmit={registerRider} style={{ display: 'flex', flexDirection: 'column', gap: '0.75rem' }}>
                {riderFormErr && <p style={{ color: '#c00', fontSize: '0.85rem', margin: 0 }}>{riderFormErr}</p>}
                <label className="form-label">Full Name *
                  <input className="form-input" required value={riderForm.name}
                    onChange={e => setRiderForm(f => ({ ...f, name: e.target.value }))} />
                </label>
                <label className="form-label">Email *
                  <input className="form-input" type="email" required value={riderForm.email}
                    onChange={e => setRiderForm(f => ({ ...f, email: e.target.value }))} />
                </label>
                <label className="form-label">Phone
                  <input className="form-input" value={riderForm.phone}
                    onChange={e => setRiderForm(f => ({ ...f, phone: e.target.value }))} />
                </label>
                <label className="form-label">Password *
                  <input className="form-input" type="password" required value={riderForm.password}
                    onChange={e => setRiderForm(f => ({ ...f, password: e.target.value }))} />
                </label>
                <label className="form-label">Plate Number *
                  <input className="form-input" required placeholder="e.g. UAP 123X" value={riderForm.plateNo}
                    onChange={e => setRiderForm(f => ({ ...f, plateNo: e.target.value }))} />
                </label>
                <div style={{ display: 'flex', gap: '0.5rem', justifyContent: 'flex-end', marginTop: '0.5rem' }}>
                  <button type="button" className="btn-outline" onClick={() => setShowRegRider(false)}>Cancel</button>
                  <button type="submit" className="btn-dark" style={{ padding: '0.5rem 1.25rem' }}>Register Rider</button>
                </div>
              </form>
            </div>
          </div>
        </div>
      )}
    </div>
    </DashboardLayout>
  );
}
