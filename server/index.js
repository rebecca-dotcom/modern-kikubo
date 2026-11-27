require('dotenv').config({ path: '../.env' });
const express = require('express');
const cors = require('cors');
const path = require('path');
const fs = require('fs');
const pinoHttp = require('pino-http');
const logger = require('./logger');

const authRoutes     = require('./routes/auth');
const productRoutes  = require('./routes/products');
const vendorRoutes   = require('./routes/vendors');
const orderRoutes    = require('./routes/orders');
const deliveryRoutes = require('./routes/delivery');
const adminRoutes    = require('./routes/admin');
const subRoutes      = require('./routes/subscriptions');
const payRoutes      = require('./routes/payments');

const app = express();

app.use(cors({ origin: process.env.CLIENT_URL, credentials: true }));
app.use(express.json());
app.use(pinoHttp({ logger }));

app.use('/api/auth',     authRoutes);
app.use('/api/products', productRoutes);
app.use('/api/vendors',  vendorRoutes);
app.use('/api/orders',   orderRoutes);
app.use('/api/delivery', deliveryRoutes);
app.use('/api/admin',         adminRoutes);
app.use('/api/subscriptions', subRoutes);
app.use('/api/payments',     payRoutes);

app.get('/api/health', (req, res) => res.json({ status: 'ok', app: 'Modern Kikubo' }));

// Serve built React frontend only when dist exists (Docker / monolithic deploy)
const clientDist = path.join(__dirname, '../client/dist');
if (fs.existsSync(clientDist)) {
  app.use(express.static(clientDist));
  app.get('*', (req, res) => res.sendFile(path.join(clientDist, 'index.html')));
}

const PORT = process.env.PORT || 5000;
app.listen(PORT, () => logger.info({ port: PORT }, 'Server running'));
