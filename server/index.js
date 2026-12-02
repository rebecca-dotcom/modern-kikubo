// index.js — Express application entry point
// Loads environment variables, registers middleware and routes, then starts
// the HTTP server. The frontend (React/Vite) is a separate process in
// development; in production it is served from the same process when the
// built /client/dist folder is present (Docker / monolithic deploy).

require('dotenv').config({ path: '../.env' }); // load .env from project root
const express = require('express');
const cors = require('cors');
const path = require('path');
const fs = require('fs');
const pinoHttp = require('pino-http');
const logger = require('./logger');

// Route modules — each file is an Express Router for one resource area.
const authRoutes     = require('./routes/auth');
const productRoutes  = require('./routes/products');
const vendorRoutes   = require('./routes/vendors');
const orderRoutes    = require('./routes/orders');
const deliveryRoutes = require('./routes/delivery');
const adminRoutes    = require('./routes/admin');
const subRoutes      = require('./routes/subscriptions');
const payRoutes      = require('./routes/payments');

const app = express();

// Allow requests only from the configured frontend origin.
// credentials: true lets the browser send cookies/auth headers cross-origin.
app.use(cors({ origin: process.env.CLIENT_URL, credentials: true }));

// Parse incoming JSON request bodies before any route handler runs.
app.use(express.json());

// Log every HTTP request and response (method, url, status, latency) using Pino.
app.use(pinoHttp({ logger }));

// Mount routers — each prefix maps to its resource router.
app.use('/api/auth',          authRoutes);
app.use('/api/products',      productRoutes);
app.use('/api/vendors',       vendorRoutes);
app.use('/api/orders',        orderRoutes);
app.use('/api/delivery',      deliveryRoutes);
app.use('/api/admin',         adminRoutes);
app.use('/api/subscriptions', subRoutes);
app.use('/api/payments',      payRoutes);

// Health-check endpoint used by Render and load balancers to confirm the
// server is running before routing real traffic to it.
app.get('/api/health', (req, res) => res.json({ status: 'ok', app: 'Modern Kikubo' }));

// Serve the built React app only when the dist folder exists.
// On Render the backend and frontend are deployed separately, so this block
// is skipped (no dist folder). In a monolithic / Docker build, Express also
// serves the frontend so only one process is needed.
const clientDist = path.join(__dirname, '../client/dist');
if (fs.existsSync(clientDist)) {
  app.use(express.static(clientDist));
  // Catch-all — return index.html for any path React Router handles on the client.
  app.get('*', (req, res) => res.sendFile(path.join(clientDist, 'index.html')));
}

const PORT = process.env.PORT || 5000;
app.listen(PORT, () => logger.info({ port: PORT }, 'Server running'));
