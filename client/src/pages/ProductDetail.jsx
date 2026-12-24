// One item: details, buying with Mobile Money, and reviews.

import { useEffect, useState } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { useAuth } from '../context/AuthContext';
import api from '../api';
import './ProductDetail.css';

// step: 'idle' | 'address' | 'payment' | 'processing' | 'success'

export default function ProductDetail() {
  const { id } = useParams();
  const navigate = useNavigate();
  const { user } = useAuth();
  const [product, setProduct] = useState(null);
  const [loading, setLoading] = useState(true);
  const [step, setStep] = useState('idle');
  const [address, setAddress] = useState('');
  const [network, setNetwork] = useState('MTN');
  const [phone, setPhone] = useState('');
  const [err, setErr] = useState('');
  const [reviews, setReviews] = useState([]);
  const [reviewAvg, setReviewAvg] = useState(0);
  const [deliveredOrder, setDeliveredOrder] = useState(null);
  const [reviewForm, setReviewForm] = useState({ rating: 5, comment: '' });
  const [reviewSubmitting, setReviewSubmitting] = useState(false);
  const [reviewDone, setReviewDone] = useState(false);

  useEffect(() => {
    api.get(`/products/${id}`)
      .then(r => setProduct(r.data))
      .catch(() => navigate('/'))
      .finally(() => setLoading(false));
    api.get(`/products/${id}/reviews`)
      .then(r => { setReviews(r.data.reviews); setReviewAvg(r.data.average); })
      .catch(() => {});
  }, [id]);

  useEffect(() => {
    if (user?.role === 'BUYER') {
      api.get('/orders').then(r => {
        const found = (r.data || []).find(o =>
          o.status === 'DELIVERED' &&
          (o.items || []).some(i => i.productId === id)
        );
        setDeliveredOrder(found || null);
      }).catch(() => {});
    }
  }, [user, id]);

  // Only buyers with a delivered order can leave a review.
  async function handleReviewSubmit(e) {
    e.preventDefault();
    if (!deliveredOrder) return;
    setReviewSubmitting(true);
    try {
      await api.post('/reviews', {
        order_id: deliveredOrder.id,
        product_id: id,
        rating: reviewForm.rating,
        comment: reviewForm.comment || null,
      });
      setReviewDone(true);
      const r = await api.get(`/products/${id}/reviews`);
      setReviews(r.data.reviews);
      setReviewAvg(r.data.average);
    } catch (e) {
      alert(e.response?.data?.error || 'Could not submit review');
    } finally {
      setReviewSubmitting(false);
    }
  }

  // Create the order, then go to Pesapal to pay.
  async function handlePay(e) {
    e.preventDefault();
    setErr('');
    setStep('processing');
    try {
      const { data } = await api.post('/payments/initiate', {
        phone,
        network,
        amount:          total,
        vendorId:        product.vendorId,
        deliveryAddress: address,
        items: [{ productId: product.id, quantity: 1, price: product.price }],
      });

      if (!data.redirect_url) throw new Error('Could not start payment. Please try again.');

      // Redirect to Pesapal payment page (MTN & Airtel options shown there)
      window.location.href = data.redirect_url;
    } catch (e) {
      setErr(e.response?.data?.error || e.message || 'Could not complete payment.');
      setStep('payment');
    }
  }

  if (loading) return <p className="detail-loading">Loading...</p>;
  if (!product) return null;

  const conditionLabel = { NEW: 'New', LIKE_NEW: 'Like New', GOOD: 'Good', FAIR: 'Fair' };
  const conditionClass = ['NEW', 'LIKE_NEW'].includes(product.condition) ? 'badge-green' : 'badge-gold';
  const total = product.price + 5000;

  return (
    <div className="detail-page">
      <div className="detail-grid">

        {/* Image */}
        <div className="detail-img-wrap">
          {product.photos[0]
            ? <img src={product.photos[0]} alt={product.title} className="detail-img" />
            : <div className="detail-img-placeholder">No photo</div>}
          <span className={`detail-badge ${conditionClass}`}>{conditionLabel[product.condition]}</span>
        </div>

        {/* Info */}
        <div className="detail-info">
          <p className="detail-category">{product.category}</p>
          <h1 className="detail-title">{product.title}</h1>
          <p className="detail-price">UGX {product.price.toLocaleString()}</p>

          <div className="detail-meta">
            <span className="meta-tag">Size: {product.size}</span>
            <span className="meta-tag">Condition: {conditionLabel[product.condition]}</span>
          </div>

          <p className="detail-desc">{product.description}</p>

          <div className="detail-vendor">
            <p className="vendor-name">🏪 {product.vendor?.shopName}</p>
            <p className="vendor-loc">📍 {product.vendor?.location}</p>
            {product.vendor?.user?.phone && (
              <p className="vendor-phone">📞 {product.vendor.user.phone}</p>
            )}
          </div>

          <div className="detail-delivery">
            <span>🛵</span>
            <span>Delivered by Safe Boda — <strong>UGX 5,000</strong> delivery fee</span>
          </div>

          {step === 'idle' && (
            <button className="btn-buy" onClick={() => setStep('address')}>
              Buy now — UGX {product.price.toLocaleString()}
            </button>
          )}

          {step === 'address' && (
            <form className="order-form" onSubmit={e => { e.preventDefault(); setStep('payment'); }}>
              <label>Delivery address
                <input required value={address} onChange={e => setAddress(e.target.value)}
                  placeholder="e.g. Ntinda, opposite Total, Kampala" />
              </label>
              <p className="order-total">Total: UGX {total.toLocaleString()} (item + delivery)</p>
              <div className="order-form-btns">
                <button type="submit" className="btn-buy">Continue to payment →</button>
                <button type="button" className="btn-cancel" onClick={() => setStep('idle')}>Cancel</button>
              </div>
            </form>
          )}

          {(step === 'payment' || step === 'processing') && (
            <PaymentModal
              total={total}
              network={network} setNetwork={setNetwork}
              phone={phone} setPhone={setPhone}
              processing={step === 'processing'}
              err={err}
              onPay={handlePay}
              onBack={() => setStep('address')}
            />
          )}

          {step === 'success' && (
            <div className="order-success">
              <div className="success-icon">✓</div>
              <strong>Payment confirmed!</strong>
              <p>UGX {total.toLocaleString()} charged to {network} {phone}</p>
              <p>Your order has been placed. A Safe Boda rider will deliver to:<br /><em>{address}</em></p>
              <button className="btn-buy" style={{ marginTop: '1rem' }} onClick={() => navigate('/orders')}>
                Track my order →
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Reviews section */}
      <div className="reviews-section">
        <h2 className="reviews-title">
          Customer Reviews
          {reviewAvg > 0 && <span className="reviews-avg"> ★ {reviewAvg.toFixed(1)}</span>}
        </h2>

        {deliveredOrder && !reviewDone && (
          <form className="review-form" onSubmit={handleReviewSubmit}>
            <p className="review-form-label">Leave your review</p>
            <div className="star-select">
              {[1,2,3,4,5].map(n => (
                <button key={n} type="button"
                  className={`star-btn ${n <= reviewForm.rating ? 'active' : ''}`}
                  onClick={() => setReviewForm(f => ({ ...f, rating: n }))}>★</button>
              ))}
            </div>
            <textarea className="review-textarea" rows={3}
              placeholder="Share your experience (optional)"
              value={reviewForm.comment}
              onChange={e => setReviewForm(f => ({ ...f, comment: e.target.value }))} />
            <button type="submit" className="btn-buy review-submit-btn" disabled={reviewSubmitting}>
              {reviewSubmitting ? 'Submitting…' : 'Submit Review'}
            </button>
          </form>
        )}

        {reviewDone && <p className="review-thanks">Thanks for your review!</p>}

        {reviews.length === 0
          ? <p className="reviews-empty">No reviews yet.</p>
          : reviews.map(r => (
            <div key={r.id} className="review-card">
              <div className="review-header">
                <span className="review-stars">{'★'.repeat(r.rating)}{'☆'.repeat(5 - r.rating)}</span>
                <span className="review-name">{r.buyer_name}</span>
                <span className="review-date">{r.created_at?.slice(0, 10)}</span>
              </div>
              {r.comment && <p className="review-comment">{r.comment}</p>}
            </div>
          ))
        }
      </div>
    </div>
  );
}

// The Mobile Money form (MTN or Airtel).
function PaymentModal({ total, network, setNetwork, phone, setPhone, processing, err, onPay, onBack }) {
  return (
    <div className="pay-modal">
      <div className="pay-modal-header">
        <div className="pay-modal-logo">
          <span className="pay-fw-badge">Powered by Pesapal</span>
        </div>
        <p className="pay-amount">UGX {total.toLocaleString()}</p>
      </div>

      <div className="pay-tabs">
        {['MTN', 'Airtel'].map(n => (
          <button
            key={n}
            type="button"
            className={`pay-tab ${network === n ? 'active' : ''}`}
            onClick={() => setNetwork(n)}
            disabled={processing}
          >
            <span className={`pay-net-icon ${n.toLowerCase()}`} />
            {n} MoMo
          </button>
        ))}
      </div>

      <form onSubmit={onPay} className="pay-form">
        {err && <p className="form-error">{err}</p>}
        <label className="pay-label">
          {network} Mobile Money number
          <input
            required
            type="tel"
            placeholder={network === 'MTN' ? '077XXXXXXX' : '075XXXXXXX'}
            value={phone}
            onChange={e => setPhone(e.target.value)}
            pattern="0[67][0-9]{8}"
            title="Enter a valid Ugandan number e.g. 0771234567"
            disabled={processing}
          />
        </label>
        <p className="pay-hint">
          You will be redirected to Pesapal to complete payment via {network} MoMo.
        </p>

        {processing ? (
          <div className="pay-processing">
            <div className="pay-spinner" />
            <span>Waiting for {network} authorisation…</span>
          </div>
        ) : (
          <div className="order-form-btns">
            <button type="submit" className="btn-buy">Pay UGX {total.toLocaleString()} →</button>
            <button type="button" className="btn-cancel" onClick={onBack}>Back</button>
          </div>
        )}
      </form>

      <p className="pay-test-note">
        ⚠ Sandbox mode — Pesapal test environment, no real charge.
      </p>
    </div>
  );
}
