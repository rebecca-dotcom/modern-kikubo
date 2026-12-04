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
function StatCard({ icon, num, label, accent, small }) {
  return (
    <div className={`stat-card${accent ? ' stat-card-accent' : ''}`}>
      <span className="stat-icon">{icon}</span>
      <p className={`stat-num${small ? ' stat-num-sm' : ''}`}>{num}</p>
      <p className="stat-label">{label}</p>
    </div>
  );
}

// ── Revenue bar chart (monthly subscription revenue) ─────────────────────────
function RevenueChart({ data }) {
  const max = Math.max(...data.map(d => Number(d.amount)), 1);
  const W = 480, H = 180;
  const PAD = { top: 16, right: 10, bottom: 44, left: 56 };
  const iw = W - PAD.left - PAD.right;
  const ih = H - PAD.top - PAD.bottom;
  const bw = Math.floor(iw / (data.length || 1));
  const gap = 8;
  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: '100%', maxWidth: W, fontFamily: 'inherit' }}>
      {[0, 0.5, 1].map((f, i) => {
        const y = PAD.top + ih * (1 - f);
        return (
          <g key={i}>
            <line x1={PAD.left} x2={PAD.left + iw} y1={y} y2={y} stroke="#eee" strokeWidth="1" />
            <text x={PAD.left - 5} y={y + 4} textAnchor="end" fontSize="9" fill="#aaa">
              {f > 0 ? `${Math.round(max * f / 1000)}k` : '0'}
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
            <rect x={x} y={y} width={w} height={h} rx="3" fill="#2F7D5B" opacity="0.85" />
            <text x={x + w / 2} y={y - 4} textAnchor="middle" fontSize="8" fill="#2F7D5B" fontWeight="700">
              {Math.round(Number(d.amount) / 1000)}k
            </text>
            <text x={x + w / 2} y={H - PAD.bottom + 14} textAnchor="middle" fontSize="9" fill="#777">
              {d.month.slice(5)}
            </text>
            <text x={x + w / 2} y={H - PAD.bottom + 25} textAnchor="middle" fontSize="8" fill="#aaa">
              {d.month.slice(0, 4)}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

// ── Orders by status bar chart ────────────────────────────────────────────────
function OrdersStatusChart({ orders }) {
  const statuses = ['PENDING', 'PAID', 'PREPARING', 'PICKED_UP', 'DELIVERED', 'CANCELLED'];
  const colors   = { PENDING:'#c07000', PAID:'#2F7D5B', PREPARING:'#0055cc', PICKED_UP:'#7b2cbf', DELIVERED:'#1a6b3a', CANCELLED:'#c00' };
  const counts   = statuses.map(s => ({ s, n: orders.filter(o => o.status === s).length }));
  const max      = Math.max(...counts.map(c => c.n), 1);
  const W = 480, H = 180;
  const PAD = { top: 10, right: 10, bottom: 44, left: 30 };
  const iw = W - PAD.left - PAD.right;
  const ih = H - PAD.top - PAD.bottom;
  const bw = Math.floor(iw / statuses.length);
  const gap = 8;
  return (
    <svg viewBox={`0 0 ${W} ${H}`} style={{ width: '100%', maxWidth: W, fontFamily: 'inherit' }}>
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
  const [searchParams] = useSearchParams();
  const tab = searchParams.get('tab') || 'overview';

  const [stats,    setStats]    = useState(null);
  const [vendors,  setVendors]  = useState([]);
  const [orders,   setOrders]   = useState([]);
  const [bodas,    setBodas]    = useState([]);
  const [subs,     setSubs]     = useState([]);
  const [payments, setPayments] = useState([]);
  const [users,    setUsers]    = useState([]);
  const [loading,  setLoading]  = useState(true);
  const [updating, setUpdating] = useState(null);
  const [error,    setError]    = useState('');

  const [orderFilter,   setOrderFilter]   = useState('ALL');
  const [vendorSearch,  setVendorSearch]  = useState('');
  const [subFilter,     setSubFilter]     = useState('ALL');

  const [selectedOrder, setSelectedOrder] = useState(null);
  const [showRegRider,  setShowRegRider]  = useState(false);
  const [riderForm,     setRiderForm]     = useState({ name: '', email: '', phone: '', password: '', plateNo: '' });
  const [riderFormErr,  setRiderFormErr]  = useState('');
  const [wsLive,        setWsLive]        = useState(false);

  const [orderPage,  setOrderPage]  = useState(1);
  const [vendorPage, setVendorPage] = useState(1);
  const [subPage,    setSubPage]    = useState(1);
  const [payPage,    setPayPage]    = useState(1);

  function reload() {
    setLoading(true); setError('');
    Promise.all([
      api.get('/admin/stats').then(r => setStats(r.data)).catch(() => {}),
      api.get('/admin/vendors').then(r => setVendors(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/orders').then(r => setOrders(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/bodas').then(r => setBodas(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/subscriptions').then(r => setSubs(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/payments').then(r => setPayments(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
      api.get('/admin/users').then(r => setUsers(Array.isArray(r.data) ? r.data : [])).catch(() => {}),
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
      await api.patch(`/admin/vendors/${id}/activate`, { isActive: !current });
      const r = await api.get('/admin/vendors');
      setVendors(Array.isArray(r.data) ? r.data : []);
    } catch (e) { alert(e.response?.data?.error || 'Failed'); }
    finally { setUpdating(null); }
  }

  async function toggleBoda(id, current) {
    setUpdating(id);
    try {
      await api.patch(`/admin/bodas/${id}/activate`, { isActive: !current });
      const r = await api.get('/admin/bodas');
      setBodas(Array.isArray(r.data) ? r.data : []);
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

  const pagedOrders   = filteredOrders.slice((orderPage - 1) * PAGE_SIZE, orderPage * PAGE_SIZE);
  const pagedVendors  = filteredVendors.slice((vendorPage - 1) * PAGE_SIZE, vendorPage * PAGE_SIZE);
  const pagedSubs     = filteredSubs.slice((subPage - 1) * PAGE_SIZE, subPage * PAGE_SIZE);
  const pagedPayments = payments.slice((payPage - 1) * PAGE_SIZE, payPage * PAGE_SIZE);

  if (loading) return (
    <DashboardLayout title="Admin Dashboard">
      <p className="dash-loading">Loading dashboard data...</p>
    </DashboardLayout>
  );

  return (
    <DashboardLayout title="Admin Dashboard">
    <div className="dashboard">

      {/* ── OVERVIEW ─────────────────────────────────────────────────────── */}
      {tab === 'overview' && (
        <div>
          <div className="dash-stats admin-stats-6">
            <StatCard icon="👥" num={stats?.total_users ?? '—'} label="Total Users" />
            <StatCard icon="🏪" num={stats?.vendors      ?? '—'} label="Vendors" />
            <StatCard icon="🛒" num={stats?.buyers       ?? '—'} label="Buyers" />
            <StatCard icon="🛵" num={stats?.boda_count   ?? '—'} label="Boda Riders" />
            <StatCard icon="📦" num={stats?.orders       ?? '—'} label="Total Orders" />
            <StatCard icon="⭐" num={stats?.active_subs  ?? '—'} label="Active Subs" accent />
          </div>

          <h2 className="dash-section-title" style={{ marginTop: '2rem' }}>Subscription Revenue</h2>
          <div className="dash-stats admin-stats-4">
            <StatCard icon="💰" num={`UGX ${fmt(stats?.sub_revenue_total)}`}     label="All-time"     small />
            <StatCard icon="📅" num={`UGX ${fmt(stats?.sub_revenue_monthly)}`}   label="This Month"   small />
            <StatCard icon="📆" num={`UGX ${fmt(stats?.sub_revenue_quarterly)}`} label="Last 90 Days" small />
            <StatCard icon="🗓️" num={`UGX ${fmt(stats?.sub_revenue_yearly)}`}    label="Last 365 Days" small />
          </div>

          <h2 className="dash-section-title" style={{ marginTop: '2rem' }}>Monthly Revenue (last 6 months)</h2>
          <div className="admin-chart-card">
            {stats?.monthly_chart?.length > 0
              ? <RevenueChart data={stats.monthly_chart} />
              : <p className="dash-empty" style={{ margin: 0 }}>No subscription revenue recorded yet.</p>}
          </div>

          <h2 className="dash-section-title" style={{ marginTop: '2rem' }}>Orders by Status</h2>
          <div className="admin-chart-card">
            {orders.length > 0
              ? <OrdersStatusChart orders={orders} />
              : <p className="dash-empty" style={{ margin: 0 }}>No orders placed yet.</p>}
          </div>

          <h2 className="dash-section-title" style={{ marginTop: '2rem' }}>Recent Orders</h2>
          {orders.length === 0
            ? <div className="orders-empty-state"><span className="orders-empty-icon">📭</span><p className="orders-empty-title">No orders yet</p></div>
            : (
              <div className="admin-table-wrap">
                <table className="admin-table">
                  <thead><tr><th>ID</th><th>Buyer</th><th>Vendor</th><th>Amount</th><th>Payment</th><th>Status</th><th>Date</th></tr></thead>
                  <tbody>
                    {orders.slice(0, 10).map(o => (
                      <tr key={o.id}>
                        <td className="mono">#{o.id.slice(-6).toUpperCase()}</td>
                        <td>{o.buyer?.name || '—'}</td>
                        <td>{o.vendor?.shopName || '—'}</td>
                        <td>UGX {fmt(o.totalAmount)}</td>
                        <td>{o.payment
                          ? <span className={`order-status-pill ${PILL[o.payment.status] || 'pill-pending'}`}>{o.payment.status}</span>
                          : <span className="admin-muted">—</span>}
                        </td>
                        <td><span className={`order-status-pill ${PILL[o.status] || 'pill-pending'}`}>{o.status?.replace('_', ' ')}</span></td>
                        <td>{fmtDate(o.createdAt)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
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

      {/* ── ACTIVITY ─────────────────────────────────────────────────────── */}
      {tab === 'activity' && (
        <div>
          <h2 className="dash-section-title">Recent Registrations</h2>
          <div className="admin-table-wrap">
            <table className="admin-table">
              <thead><tr><th>Name</th><th>Email</th><th>Phone</th><th>Role</th></tr></thead>
              <tbody>
                {users.slice(0, 20).map(u => (
                  <tr key={u.id}>
                    <td style={{ fontWeight: 600 }}>{u.name}</td>
                    <td>{u.email}</td>
                    <td>{u.phone}</td>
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
          </div>

          <h2 className="dash-section-title" style={{ marginTop: '2rem' }}>Recent Subscriptions</h2>
          <div className="admin-table-wrap">
            <table className="admin-table">
              <thead><tr><th>Shop</th><th>Owner</th><th>Plan</th><th>Amount</th><th>Status</th><th>Date</th></tr></thead>
              <tbody>
                {subs.slice(0, 10).map(s => (
                  <tr key={s.id}>
                    <td style={{ fontWeight: 600 }}>{s.vendor?.shopName}</td>
                    <td>{s.vendor?.user?.name}</td>
                    <td>{s.plan}</td>
                    <td>UGX {fmt(s.amount)}</td>
                    <td><span className={`order-status-pill ${PILL[s.status] || 'pill-pending'}`}>{s.status}</span></td>
                    <td>{fmtDate(s.paidAt)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <h2 className="dash-section-title" style={{ marginTop: '2rem' }}>Recent Deliveries</h2>
          <div className="admin-table-wrap">
            <table className="admin-table">
              <thead><tr><th>Order</th><th>Rider</th><th>Plate</th><th>Status</th><th>Date</th></tr></thead>
              <tbody>
                {orders.filter(o => o.boda).slice(0, 10).map(o => (
                  <tr key={o.id}>
                    <td className="mono">#{o.id.slice(-6).toUpperCase()}</td>
                    <td>{o.boda?.user?.name}</td>
                    <td className="mono">{o.boda?.plateNo}</td>
                    <td><span className={`order-status-pill ${PILL[o.status] || 'pill-pending'}`}>{o.status?.replace('_', ' ')}</span></td>
                    <td>{fmtDate(o.createdAt)}</td>
                  </tr>
                ))}
                {orders.filter(o => o.boda).length === 0 && (
                  <tr><td colSpan="5" className="admin-muted" style={{ padding: '1rem', textAlign: 'center' }}>No assigned deliveries yet</td></tr>
                )}
              </tbody>
            </table>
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
