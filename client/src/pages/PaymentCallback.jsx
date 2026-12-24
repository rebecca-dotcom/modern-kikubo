// Where Pesapal sends the buyer back after paying.

import { useEffect, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import api from '../api';

export default function PaymentCallback() {
  const [params]   = useSearchParams();
  const navigate   = useNavigate();
  const [msg, setMsg] = useState('Confirming your payment…');

  // Ask our API whether the payment really succeeded.
  useEffect(() => {
    const trackingId = params.get('OrderTrackingId');
    if (!trackingId) { navigate('/'); return; }

    api.get(`/payments/verify/${trackingId}`)
      .then(({ data }) => {
        if (data.status === 'successful') {
          navigate('/orders?paid=1');
        } else if (data.status === 'failed') {
          setMsg('Payment was not completed. You can try again from your order.');
          setTimeout(() => navigate('/orders'), 3000);
        } else {
          setMsg('Payment is still processing. Check your orders in a moment.');
          setTimeout(() => navigate('/orders'), 3000);
        }
      })
      .catch(() => {
        setMsg('Could not confirm payment. Check your orders page.');
        setTimeout(() => navigate('/orders'), 3000);
      });
  }, []);

  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center',
                  justifyContent: 'center', minHeight: '60vh', gap: '1rem' }}>
      <div style={{ width: 40, height: 40, border: '4px solid #ccc',
                    borderTopColor: '#1a1a1a', borderRadius: '50%',
                    animation: 'spin 0.8s linear infinite' }} />
      <p style={{ fontFamily: 'Calibri, sans-serif', fontSize: '1.1rem' }}>{msg}</p>
      <style>{`@keyframes spin { to { transform: rotate(360deg); } }`}</style>
    </div>
  );
}
