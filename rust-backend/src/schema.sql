-- Base schema, run on every startup. Safe on an existing database: nothing is dropped or rewritten.

DO $$ BEGIN CREATE TYPE "Role" AS ENUM ('ADMIN', 'VENDOR', 'BUYER', 'BODA'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN CREATE TYPE "Category" AS ENUM ('WOMEN', 'MEN', 'CHILDREN', 'SPORTS'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN CREATE TYPE "Condition" AS ENUM ('NEW', 'LIKE_NEW', 'GOOD', 'FAIR'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN CREATE TYPE "OrderStatus" AS ENUM ('PENDING', 'PAID', 'PREPARING', 'PICKED_UP', 'DELIVERED', 'CANCELLED'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN CREATE TYPE "SubStatus" AS ENUM ('ACTIVE', 'EXPIRED', 'PENDING'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN CREATE TYPE "PayMethod" AS ENUM ('MTN', 'AIRTEL', 'CASH'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;
DO $$ BEGIN CREATE TYPE "PayStatus" AS ENUM ('PENDING', 'SUCCESS', 'FAILED'); EXCEPTION WHEN duplicate_object THEN NULL; END $$;

CREATE TABLE IF NOT EXISTS "User" (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    email       TEXT NOT NULL UNIQUE,
    phone       TEXT NOT NULL UNIQUE,
    password    TEXT NOT NULL,
    role        "Role" NOT NULL DEFAULT 'BUYER',
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS "Vendor" (
    id          TEXT PRIMARY KEY,
    "userId"    TEXT NOT NULL UNIQUE REFERENCES "User"(id) ON UPDATE CASCADE,
    "shopName"  TEXT NOT NULL,
    location    TEXT NOT NULL,
    description TEXT,
    "isActive"  BOOLEAN NOT NULL DEFAULT false,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS "Subscription" (
    id          TEXT PRIMARY KEY,
    "vendorId"  TEXT NOT NULL REFERENCES "Vendor"(id) ON UPDATE CASCADE,
    "paidAt"    TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "expiresAt" TIMESTAMP(3) NOT NULL,
    amount      INTEGER NOT NULL DEFAULT 15000,
    status      "SubStatus" NOT NULL DEFAULT 'ACTIVE'
);
ALTER TABLE "Subscription" ADD COLUMN IF NOT EXISTS plan TEXT NOT NULL DEFAULT 'MONTHLY';

CREATE TABLE IF NOT EXISTS "Product" (
    id            TEXT PRIMARY KEY,
    "vendorId"    TEXT NOT NULL REFERENCES "Vendor"(id) ON UPDATE CASCADE,
    title         TEXT NOT NULL,
    description   TEXT,
    price         INTEGER NOT NULL,
    category      "Category" NOT NULL,
    size          TEXT,
    condition     "Condition" NOT NULL,
    photos        TEXT[],
    "isAvailable" BOOLEAN NOT NULL DEFAULT true,
    "createdAt"   TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE IF NOT EXISTS "Boda" (
    id         TEXT PRIMARY KEY,
    "userId"   TEXT NOT NULL UNIQUE REFERENCES "User"(id) ON UPDATE CASCADE,
    "plateNo"  TEXT NOT NULL,
    "isActive" BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS "Order" (
    id                TEXT PRIMARY KEY,
    "buyerId"         TEXT NOT NULL REFERENCES "User"(id) ON UPDATE CASCADE,
    "vendorId"        TEXT NOT NULL REFERENCES "Vendor"(id) ON UPDATE CASCADE,
    "bodaId"          TEXT REFERENCES "Boda"(id) ON DELETE SET NULL ON UPDATE CASCADE,
    status            "OrderStatus" NOT NULL DEFAULT 'PENDING',
    "totalAmount"     INTEGER NOT NULL,
    "deliveryFee"     INTEGER NOT NULL DEFAULT 5000,
    "deliveryAddress" TEXT NOT NULL,
    "createdAt"       TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updatedAt"       TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);
-- Older databases have no default here, and the API does not send this column.
ALTER TABLE "Order" ALTER COLUMN "updatedAt" SET DEFAULT CURRENT_TIMESTAMP;

CREATE TABLE IF NOT EXISTS "OrderItem" (
    id          TEXT PRIMARY KEY,
    "orderId"   TEXT NOT NULL REFERENCES "Order"(id) ON UPDATE CASCADE,
    "productId" TEXT NOT NULL REFERENCES "Product"(id) ON UPDATE CASCADE,
    quantity    INTEGER NOT NULL DEFAULT 1,
    price       INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS "Payment" (
    id          TEXT PRIMARY KEY,
    "orderId"   TEXT NOT NULL UNIQUE REFERENCES "Order"(id) ON UPDATE CASCADE,
    amount      INTEGER NOT NULL,
    method      "PayMethod" NOT NULL,
    status      "PayStatus" NOT NULL DEFAULT 'PENDING',
    reference   TEXT,
    "createdAt" TIMESTAMP(3) NOT NULL DEFAULT CURRENT_TIMESTAMP
);
