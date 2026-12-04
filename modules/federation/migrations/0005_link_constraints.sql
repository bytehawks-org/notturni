-- noct: hand written. db.toml cannot express a partial index or a check constraint.

-- at most one open (pending or active) link per peer
CREATE UNIQUE INDEX "uq_federation_links_one_open" ON "federation_links" ("peer_fqdn")
    WHERE "state" IN ('pending_out', 'pending_in', 'active');

-- the sharing flags follow state, direction and mode: the requester shares with the receiver
ALTER TABLE "federation_links" ADD CONSTRAINT "ck_federation_links_shares" CHECK (
    ("state" = 'active' AND "mode" IS NOT NULL
        AND "share_out" = ("mode" = 'two_way' OR "direction" = 'outbound')
        AND "share_in" = ("mode" = 'two_way' OR "direction" = 'inbound'))
    OR ("state" <> 'active' AND NOT "share_out" AND NOT "share_in")
);

-- a link never grants more than the request
ALTER TABLE "federation_links" ADD CONSTRAINT "ck_federation_links_mode" CHECK (
    "mode" IS NULL OR "mode" = 'one_way' OR "requested_mode" = 'two_way'
);

-- a pending state belongs to its direction
ALTER TABLE "federation_links" ADD CONSTRAINT "ck_federation_links_pending" CHECK (
    ("state" <> 'pending_out' OR "direction" = 'outbound') AND ("state" <> 'pending_in' OR "direction" = 'inbound')
);

ALTER TABLE "federation_settings" ADD CONSTRAINT "ck_federation_settings_single_row" CHECK ("id" = 1);
