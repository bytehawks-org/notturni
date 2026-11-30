-- Hand written: db.toml cannot express a partial index.
-- At most one instance key can be active.
CREATE UNIQUE INDEX "uq_federation_keys_one_active" ON "federation_keys" ("state") WHERE "state" = 'active';
