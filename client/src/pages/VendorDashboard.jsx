// The seller's dashboard: shop, listings, orders and subscription.

import { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import api from '../api';
import DashboardLayout from '../components/DashboardLayout';
import './Dashboard.css';

const EMPTY_PRODUCT = { title: '', description: '', price: '', category: 'WOMEN', size: '', condition: 'GOOD' };

const PLANS = [
  { key: 'MONTHLY',   label: 'Monthly',   price: 'UGX 15,000',  days: '30 days'  },
  { key: 'QUARTERLY', label: 'Quarterly', price: 'UGX 145,000', days: '90 days'  },
  { key: 'YEARLY',    label: 'Yearly',    price: 'UGX 180,000', days: '365 days' },
];

const STATUS_PILL = {
  PENDING:   'pill-pending',
  PAID:      'pill-paid',
  PREPARING: 'pill-preparing',
  PICKED_UP: 'pill-picked-up',
  DELIVERED: 'pill-delivered',
  CANCELLED: 'pill-cancelled',
};

// Form for paying the seller subscription.
function SubscribeModal({ onClose, onSuccess }) {
  const [plan, setPlan]       = useState('MONTHLY');
  const [provider, setProvider] = useState('MTN');
  const [phone, setPhone]     = useState('');
  const [step, setStep]       = useState('form'); // form | processing | success
  const [err, setErr]         = useState('');

  async function handlePay(e) {
    e.preventDefault();
    setErr('');
    setStep('processing');
    await new Promise(r => setTimeout(r, 2200));
    try {
      await api.post('/subscriptions/pay', { plan, phone, provider });
      setStep('success');
    } catch (e) {
      setErr(e.response?.data?.error || 'Payment failed');
      setStep('form');
    }
  }

  return (
    <div style={{ position:'fixed', inset:0, background:'rgba(0,0,0,0.5)', display:'flex', alignItems:'center', justifyContent:'center', zIndex:1000 }}>
      <div style={{ background:'#fff', borderRadius:'12px', padding:'2rem', width:'100%', maxWidth:'420px', position:'relative' }}>
        {step === 'success' ? (
          <div style={{ textAlign:'center', padding:'1rem 0' }}>
            <div style={{ fontSize:'2.5rem', marginBottom:'0.75rem' }}>✅</div>
            <h2 style={{ margin:'0 0 0.5rem' }}>Shop Activated!</h2>
            <p style={{ color:'#555', marginBottom:'1.5rem' }}>Your subscription is now active. You can start selling.</p>
            <button className="btn-dark" onClick={onSuccess}>Go to my shop →</button>
          </div>
        ) : step === 'processing' ? (
          <div style={{ textAlign:'center', padding:'2rem 0' }}>
            <div style={{ fontSize:'2rem', marginBottom:'1rem' }}>⏳</div>
            <p style={{ fontWeight:600 }}>Processing payment...</p>
            <p style={{ color:'#666', fontSize:'0.85rem' }}>Check your phone for the {provider} MoMo prompt</p>
          </div>
        ) : (
          <>
            <button onClick={onClose} style={{ position:'absolute', top:'1rem', right:'1rem', background:'none', border:'none', fontSize:'1.2rem', cursor:'pointer' }}>✕</button>
            <h2 style={{ margin:'0 0 1.5rem' }}>Activate your shop</h2>
            {err && <p style={{ color:'#c00', fontSize:'0.85rem', marginBottom:'1rem' }}>{err}</p>}

            <p style={{ fontWeight:600, marginBottom:'0.5rem' }}>Choose a plan</p>
            <div style={{ display:'flex', gap:'0.5rem', marginBottom:'1.25rem' }}>
              {PLANS.map(p => (
                <button key={p.key} onClick={() => setPlan(p.key)}
                  style={{ flex:1, padding:'0.6rem 0.4rem', borderRadius:'8px', border:`2px solid ${plan===p.key?'#2F7D5B':'#ddd'}`, background: plan===p.key?'#f0faf5':'#fff', cursor:'pointer', fontSize:'0.78rem', textAlign:'center' }}>
                  <strong>{p.label}</strong><br/>{p.price}<br/><span style={{ color:'#888' }}>{p.days}</span>
                </button>
              ))}
            </div>

            <p style={{ fontWeight:600, marginBottom:'0.5rem' }}>Pay with</p>
            <div style={{ display:'flex', gap:'0.75rem', marginBottom:'1.25rem' }}>
              {['MTN','AIRTEL'].map(pr => (
                <button key={pr} onClick={() => setProvider(pr)}
                  style={{ flex:1, padding:'0.6rem', borderRadius:'8px', border:`2px solid ${provider===pr?'#2F7D5B':'#ddd'}`, background: provider===pr?'#f0faf5':'#fff', cursor:'pointer', fontWeight:600, fontSize:'0.9rem' }}>
                  {pr === 'MTN' ? '🟡 MTN MoMo' : '🔴 Airtel Money'}
                </button>
              ))}
            </div>

            <form onSubmit={handlePay}>
              <label style={{ display:'block', fontWeight:600, marginBottom:'0.4rem' }}>Mobile number</label>
              <input required placeholder="e.g. 0771234567" value={phone} onChange={e => setPhone(e.target.value)}
                style={{ width:'100%', padding:'0.6rem 0.75rem', borderRadius:'8px', border:'1px solid #ddd', fontSize:'0.95rem', marginBottom:'1.25rem', boxSizing:'border-box' }} />
              <button type="submit" className="btn-dark" style={{ width:'100%' }}>Pay & Activate →</button>
            </form>
          </>
        )}
      </div>
    </div>
  );
}

export default function VendorDashboard() {
  const [data, setData]           = useState(null);
  const [noShop, setNoShop]       = useState(false);
  const [shopForm, setShopForm]   = useState({ shopName: '', location: '', description: '' });
  const [saving, setSaving]       = useState(false);
  const [err, setErr]             = useState('');

  const [showAdd, setShowAdd]     = useState(false);
  const [product, setProduct]     = useState(EMPTY_PRODUCT);
  const [photoFile, setPhotoFile] = useState(null);
  const [photoPreview, setPhotoPreview] = useState('');
  const [addErr, setAddErr]       = useState('');
  const [addSaving, setAddSaving] = useState(false);
  const [deletingId, setDeletingId] = useState(null);
  const [editProduct, setEditProduct] = useState(null);  // null | product object
  const [editSaving, setEditSaving]   = useState(false);
  const [editErr, setEditErr]         = useState('');
  const [showSubscribe, setShowSubscribe] = useState(false);

  const [searchParams] = useSearchParams();

  // Auto-open subscribe modal when ?tab=subscription is in the URL
  useEffect(() => {
    if (searchParams.get('tab') === 'subscription') setShowSubscribe(true);
  }, [searchParams]);

  // Fetch the shop, its listings and orders.
  function load() {
    api.get('/vendors/me')
      .then((r) => setData(r.data))
      .catch(() => setNoShop(true));
  }

  useEffect(() => { load(); }, []);

  // First step for a new seller.
  async function createShop(e) {
    e.preventDefault();
    setSaving(true); setErr('');
    try {
      await api.post('/vendors/register', shopForm);
      load(); setNoShop(false);
    } catch (e) {
      setErr(e.response?.data?.error || 'Something went wrong');
    } finally { setSaving(false); }
  }

  function handlePhotoChange(e) {
    const file = e.target.files[0];
    if (!file) return;
    setPhotoFile(file);
    setPhotoPreview(URL.createObjectURL(file));
  }

  // Remove a listing.
  async function deleteListing(id) {
    if (!window.confirm('Delete this listing?')) return;
    setDeletingId(id);
    try {
      await api.delete(`/products/${id}`);
      load();
    } catch (e) {
      alert('Could not delete listing');
    } finally { setDeletingId(null); }
  }

  // Save changes to a listing.
  async function saveEdit(e) {
    e.preventDefault();
    setEditSaving(true); setEditErr('');
    try {
      let photos = editProduct.photos;
      if (editProduct._newFile) {
        const url = await uploadToCloudinary(editProduct._newFile);
        photos = [url];
      }
      await api.patch(`/products/${editProduct.id}`, {
        title:       editProduct.title,
        description: editProduct.description,
        price:       Number(editProduct.price),
        category:    editProduct.category,
        size:        editProduct.size,
        condition:   editProduct.condition,
        photos,
      });
      setEditProduct(null);
      load();
    } catch (e) {
      setEditErr(e.response?.data?.message || e.message || 'Could not save changes');
    } finally { setEditSaving(false); }
  }

  // Photos are stored on Cloudinary; we keep only the link.
  async function uploadToCloudinary(file) {
    const form = new FormData();
    form.append('file', file);
    form.append('upload_preset', 'kikubo_uploads');
    const res = await fetch('https://api.cloudinary.com/v1_1/craft0tq/image/upload', {
      method: 'POST',
      body: form,
    });
    if (!res.ok) throw new Error('Photo upload failed');
    const data = await res.json();
    return data.secure_url;
  }

  // Upload photos, then create the listing. The API fills in details with AI.
  async function addListing(e) {
    e.preventDefault();
    setAddSaving(true); setAddErr('');
    try {
      let photos = [];
      if (photoFile) {
        const url = await uploadToCloudinary(photoFile);
        photos = [url];
      }
      await api.post('/products', { ...product, price: Number(product.price), photos });
      setProduct(EMPTY_PRODUCT);
      setPhotoFile(null);
      setPhotoPreview('');
      setShowAdd(false);
      load();
    } catch (e) {
      setAddErr(e.response?.data?.message || e.message || 'Could not save listing');
    } finally { setAddSaving(false); }
  }

  if (!data && !noShop) return <DashboardLayout title="Vendor Dashboard"><p className="dash-loading">Loading your shop...</p></DashboardLayout>;

  if (noShop) return (
    <DashboardLayout title="Set up your shop">
    <div className="dashboard">
      <p className="dash-sub" style={{ marginBottom: '2rem' }}>Tell buyers about your store</p>
      <form onSubmit={createShop} className="shop-setup-form">
        {err && <p className="form-error">{err}</p>}
        <label>Shop name
          <input required value={shopForm.shopName} onChange={e => setShopForm({...shopForm, shopName: e.target.value})} placeholder="e.g. Apio's Boutique" />
        </label>
        <label>Location
          <input required value={shopForm.location} onChange={e => setShopForm({...shopForm, location: e.target.value})} placeholder="e.g. Owino Market, Kampala" />
        </label>
        <label>Description (optional)
          <textarea rows={3} value={shopForm.description} onChange={e => setShopForm({...shopForm, description: e.target.value})} placeholder="What do you sell?" />
        </label>
        <button type="submit" disabled={saving} className="btn-dark">
          {saving ? 'Creating...' : 'Open my shop →'}
        </button>
      </form>
    </div>
    </DashboardLayout>
  );

  return (
    <DashboardLayout title={data.shopName}>
    {showSubscribe && (
      <SubscribeModal
        onClose={() => setShowSubscribe(false)}
        onSuccess={() => { setShowSubscribe(false); load(); }}
      />
    )}
    {editProduct && (
      <div style={{ position:'fixed', inset:0, background:'rgba(0,0,0,0.5)', display:'flex',
                    alignItems:'center', justifyContent:'center', zIndex:1000, padding:'1rem' }}>
        <div style={{ background:'#fff', borderRadius:'12px', padding:'2rem', width:'100%',
                      maxWidth:'480px', maxHeight:'90vh', overflowY:'auto', position:'relative' }}>
          <button onClick={() => setEditProduct(null)}
            style={{ position:'absolute', top:'1rem', right:'1rem', background:'none',
                     border:'none', fontSize:'1.2rem', cursor:'pointer' }}>✕</button>
          <h2 style={{ margin:'0 0 1.5rem' }}>Edit listing</h2>
          <form onSubmit={saveEdit} className="shop-setup-form">
            {editErr && <p className="form-error">{editErr}</p>}
            <label>Title
              <input required value={editProduct.title}
                onChange={e => setEditProduct({ ...editProduct, title: e.target.value })} />
            </label>
            <label>Description
              <textarea rows={2} value={editProduct.description || ''}
                onChange={e => setEditProduct({ ...editProduct, description: e.target.value })} />
            </label>
            <div className="form-row">
              <label>Price (UGX)
                <input required type="number" min="1000" value={editProduct.price}
                  onChange={e => setEditProduct({ ...editProduct, price: e.target.value })} />
              </label>
              <label>Size
                <input value={editProduct.size || ''}
                  onChange={e => setEditProduct({ ...editProduct, size: e.target.value })} />
              </label>
            </div>
            <div className="form-row">
              <label>Category
                <select value={editProduct.category}
                  onChange={e => setEditProduct({ ...editProduct, category: e.target.value })}>
                  <option value="WOMEN">Women</option>
                  <option value="MEN">Men</option>
                  <option value="CHILDREN">Children</option>
                  <option value="SPORTS">Sports</option>
                </select>
              </label>
              <label>Condition
                <select value={editProduct.condition}
                  onChange={e => setEditProduct({ ...editProduct, condition: e.target.value })}>
                  <option value="NEW">New</option>
                  <option value="LIKE_NEW">Like New</option>
                  <option value="GOOD">Good</option>
                  <option value="FAIR">Fair</option>
                </select>
              </label>
            </div>
            <label>Replace photo (optional)
              <input type="file" accept="image/*"
                onChange={e => setEditProduct({ ...editProduct, _newFile: e.target.files[0] || null })} />
            </label>
            {editProduct.photos?.[0] && !editProduct._newFile && (
              <img src={editProduct.photos[0]} alt="current"
                style={{ width:'80px', height:'100px', objectFit:'cover', borderRadius:'6px' }} />
            )}
            <button type="submit" disabled={editSaving} className="btn-dark">
              {editSaving ? 'Saving...' : 'Save changes →'}
            </button>
          </form>
        </div>
      </div>
    )}
    <div className="dashboard">
      <div className="dash-header">
        <p className="dash-sub">{data.location}</p>
        <span className={`status-badge ${data.isActive ? 'active' : 'inactive'}`}>
          {data.isActive ? 'Active' : 'Inactive'}
        </span>
      </div>

      {(() => {
        const sub = data.subscriptions[0];
        const isSubActive = sub?.status === 'ACTIVE';
        const paidStatuses = ['PAID','PREPARING','PICKED_UP','DELIVERED'];
        const earnings = data.orders
          .filter(o => paidStatuses.includes(o.status))
          .reduce((sum, o) => sum + o.totalAmount, 0);
        const pendingCount = data.orders.filter(o => o.status === 'PENDING').length;
        const expiryLabel = sub?.expiresAt
          ? new Date(sub.expiresAt).toLocaleDateString('en-UG', { day: 'numeric', month: 'short', year: 'numeric' })
          : null;
        return (
          <div className="dash-stats">
            <div className="stat-card">
              <span className="stat-icon">🛍️</span>
              <p className="stat-num">{data.products.length}</p>
              <p className="stat-label">Listings</p>
            </div>
            <div className="stat-card">
              <span className="stat-icon">📦</span>
              <p className="stat-num">{data.orders.length}</p>
              <p className="stat-label">Total Orders</p>
              {pendingCount > 0 && <p className="stat-sub">{pendingCount} pending</p>}
            </div>
            <div className="stat-card">
              <span className="stat-icon">💰</span>
              <p className={`stat-num earnings`}>
                UGX {earnings.toLocaleString()}
              </p>
              <p className="stat-label">Revenue (paid)</p>
            </div>
            <div className="stat-card stat-card-accent">
              <span className="stat-icon">{isSubActive ? '✅' : '🔒'}</span>
              <p className={`stat-num ${isSubActive ? 'sub-active' : 'sub-inactive'}`}>
                {isSubActive ? 'Active' : 'Inactive'}
              </p>
              <p className="stat-label">Subscription</p>
              {expiryLabel && <p className="stat-sub">Expires {expiryLabel}</p>}
            </div>
          </div>
        );
      })()}

      {!data.isActive && (
        <div className="sub-alert-block">
          <div>
            <strong>Your shop is currently inactive</strong>
            <p>Activate a subscription to make your listings visible to buyers.</p>
          </div>
          <button className="btn-dark" style={{ background:'#2F7D5B', whiteSpace:'nowrap' }}
            onClick={() => setShowSubscribe(true)}>
            View Subscription Plans
          </button>
        </div>
      )}

      {/* Add listing section */}
      <div className="dash-section-header">
        <h2 className="dash-section-title" style={{ margin: 0 }}>My listings</h2>
        <button className="btn-dark" style={{ fontSize: '0.85rem', padding: '0.5rem 1rem' }} onClick={() => setShowAdd(!showAdd)}>
          {showAdd ? 'Cancel' : '+ Add listing'}
        </button>
      </div>

      {showAdd && (
        <form onSubmit={addListing} className="shop-setup-form" style={{ marginBottom: '2rem' }}>
          {addErr && <p className="form-error">{addErr}</p>}
          <label>Item title
            <input required placeholder="e.g. Blue Ankara Dress" value={product.title} onChange={e => setProduct({...product, title: e.target.value})} />
          </label>
          <label>Description
            <textarea rows={2} placeholder="Describe the item — size, brand, any flaws" value={product.description} onChange={e => setProduct({...product, description: e.target.value})} />
          </label>
          <div className="form-row">
            <label>Price (UGX)
              <input required type="number" min="1000" placeholder="e.g. 25000" value={product.price} onChange={e => setProduct({...product, price: e.target.value})} />
            </label>
            <label>Size
              <input placeholder="AI will detect — or type e.g. M, L, 32" value={product.size} onChange={e => setProduct({...product, size: e.target.value})} />
            </label>
          </div>
          <div className="form-row">
            <label>Category
              <select value={product.category} onChange={e => setProduct({...product, category: e.target.value})}>
                <option value="WOMEN">Women</option>
                <option value="MEN">Men</option>
                <option value="CHILDREN">Children</option>
                <option value="SPORTS">Sports</option>
              </select>
            </label>
            <label>Condition
              <select value={product.condition} onChange={e => setProduct({...product, condition: e.target.value})}>
                <option value="NEW">New</option>
                <option value="LIKE_NEW">Like New</option>
                <option value="GOOD">Good</option>
                <option value="FAIR">Fair</option>
              </select>
            </label>
          </div>
          <label>Photo
            <input type="file" accept="image/*" onChange={handlePhotoChange} />
          </label>
          {photoPreview && <img src={photoPreview} alt="preview" style={{ width: '120px', height: '150px', objectFit: 'cover', borderRadius: '8px' }} />}
          <button type="submit" disabled={addSaving} className="btn-dark">
            {addSaving ? (photoFile ? 'Uploading photo...' : 'Saving...') : 'Save listing →'}
          </button>
        </form>
      )}

      {data.products.length === 0 ? (
        <p className="dash-empty">No listings yet. Click "+ Add listing" to add your first item.</p>
      ) : (
        <div className="listings-grid">
          {data.products.map(p => (
            <div key={p.id} className="listing-card">
              {p.photos[0]
                ? <img src={p.photos[0]} alt={p.title} className="listing-img" />
                : <div className="listing-img listing-no-photo">No photo</div>}
              <div className="listing-info">
                <div style={{ display:'flex', justifyContent:'space-between', alignItems:'flex-start', gap:'4px', marginBottom:'4px' }}>
                  <p className="listing-title" style={{ margin:0 }}>{p.title}</p>
                  <span className={`listing-avail ${(p.isAvailable && data.isActive) ? 'avail-yes' : 'avail-no'}`}>
                    {(p.isAvailable && data.isActive) ? 'Live' : 'Hidden'}
                  </span>
                </div>
                <p className="listing-meta">{p.category} · Size {p.size || '—'} · {p.condition.replace('_', ' ')}</p>
                <p className="listing-price">UGX {p.price.toLocaleString()}</p>
                <div style={{ display:'flex', gap:'0.4rem', marginTop:'0.6rem' }}>
                  <a href={`/products/${p.id}`}
                    style={{ flex:1, padding:'0.35rem 0', borderRadius:'6px',
                             border:'1px solid #bbb', background:'#fff',
                             color:'#555', fontSize:'0.8rem', fontWeight:600,
                             textDecoration:'none', textAlign:'center', display:'block' }}>
                    View
                  </a>
                  <button
                    style={{ flex:1, padding:'0.35rem 0', borderRadius:'6px',
                             border:'1px solid #2F7D5B', background:'#fff',
                             color:'#2F7D5B', cursor:'pointer', fontSize:'0.8rem', fontWeight:600 }}
                    onClick={() => setEditProduct({ ...p, _newFile: null })}
                  >Edit</button>
                  <button
                    className="btn-delete" style={{ flex:1 }}
                    onClick={() => deleteListing(p.id)}
                    disabled={deletingId === p.id}
                  >
                    {deletingId === p.id ? '...' : 'Delete'}
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      <h2 className="dash-section-title" style={{ marginTop: '2.5rem' }}>Recent orders</h2>
      {data.orders.length === 0 ? (
        <div className="orders-empty-state">
          <span className="orders-empty-icon">📭</span>
          <p className="orders-empty-title">No orders yet</p>
          <p className="orders-empty-sub">When buyers purchase your items, their orders will appear here.</p>
        </div>
      ) : (
        <div className="orders-list">
          {data.orders.slice(0, 10).map((o) => (
            <div key={o.id} className="order-row">
              <span className="order-id">#{o.id.slice(-6).toUpperCase()}</span>
              <span>UGX {o.totalAmount.toLocaleString()}</span>
              <span className={`order-status-pill ${STATUS_PILL[o.status] || 'pill-pending'}`}>
                {o.status.replace('_', ' ')}
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
    </DashboardLayout>
  );
}
