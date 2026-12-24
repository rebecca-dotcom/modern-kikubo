// The buyer's order history.

import { useEffect, useState } from 'react';
import api from '../api';
import DashboardLayout from '../components/DashboardLayout';
import './Dashboard.css';

const STATUS_COLOR = { PENDING:'#c07000', PAID:'#2F7D5B', PREPARING:'#1a6b3a', PICKED_UP:'#0055aa', DELIVERED:'#1a6b3a', CANCELLED:'#c00' };

export default function BuyerDashboard() {
  const [orders, setOrders] = useState(null);
  const [cancelling, setCancelling] = useState(null);

  // Orders can be cancelled only while still pending.
  async function cancelOrder(id) {
    if (!window.confirm('Cancel this order?')) return;
    setCancelling(id);
    try {
      await api.patch(`/orders/${id}`, { status: 'CANCELLED' });
      const r = await api.get('/orders');
      setOrders(Array.isArray(r.data) ? r.data : []);
    } catch (e) {
      alert(e.response?.data?.error || 'Could not cancel order');
    } finally { setCancelling(null); }
  }

  // Load the buyer's orders.
  useEffect(() => {
    api.get('/orders').then(r => setOrders(Array.isArray(r.data) ? r.data : [])).catch(() => setOrders([]));
  }, []);

  if (!orders) return <DashboardLayout title="My Orders"><p className="dash-loading">Loading your orders...</p></DashboardLayout>;

  return (
    <DashboardLayout title="My Orders">
    <div className="dashboard">
      {orders.length === 0 ? (
        <div style={{ textAlign: 'center', padding: '4rem 0' }}>
          <p style={{ fontSize: '1.1rem', marginBottom: '1rem' }}>You haven't ordered anything yet.</p>
          <a href="/" style={{ color: '#2F7D5B', fontWeight: 700 }}>Browse listings →</a>
        </div>
      ) : (
        <div className="orders-list">
          {orders.map(o => (
            <div key={o.id} className="order-card">
              <div className="order-card-top">
                <span className="order-id">Order #{o.id.slice(-6).toUpperCase()}</span>
                <span className="order-status-pill" style={{ background: STATUS_COLOR[o.status] + '20', color: STATUS_COLOR[o.status] }}>
                  {o.status.replace('_', ' ')}
                </span>
              </div>
              <div className="order-items-list">
                {o.items.map(item => (
                  <div key={item.id} className="order-item-row">
                    <span>{item.product?.title || 'Item'}</span>
                    <span>UGX {item.price.toLocaleString()}</span>
                  </div>
                ))}
              </div>
              <div className="order-card-bottom">
                <span className="order-address">📍 {o.deliveryAddress}</span>
                <span className="order-total">Total: UGX {o.totalAmount.toLocaleString()}</span>
              </div>
              {o.boda && (
                <div className="order-boda">
                  🛵 Rider: <strong>{o.boda.user?.name}</strong> · {o.boda.plateNo}
                </div>
              )}
              {o.status === 'PENDING' && (
                <button
                  onClick={() => cancelOrder(o.id)}
                  disabled={cancelling === o.id}
                  style={{ marginTop:'0.5rem', padding:'0.35rem 0.9rem', borderRadius:'6px',
                           border:'1px solid #c00', background:'#fff', color:'#c00',
                           cursor:'pointer', fontSize:'0.82rem', fontWeight:600 }}>
                  {cancelling === o.id ? 'Cancelling...' : 'Cancel order'}
                </button>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
    </DashboardLayout>
  );
}
