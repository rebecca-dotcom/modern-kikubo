// logger.js — structured JSON logger (Pino)
// Pino writes one JSON object per log line, which log-aggregation tools
// (Render logs, Datadog, Loki) can query by field (level, url, latency, etc.).
// In development, pino-pretty reformats those JSON lines into readable colour output.

const pino = require('pino');

module.exports = pino({
  // LOG_LEVEL env var lets you switch to 'debug' on staging without redeploying.
  level: process.env.LOG_LEVEL || 'info',

  // pino-pretty is only for local development — it adds overhead and
  // loses the machine-readable structure needed in production.
  transport: process.env.NODE_ENV === 'production'
    ? undefined
    : { target: 'pino-pretty', options: { colorize: true } },
});
