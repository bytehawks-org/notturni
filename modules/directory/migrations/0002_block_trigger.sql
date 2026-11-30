-- noct: hand written. db.toml cannot express a trigger.

-- A block of an instance marks its directory entry in the same transaction. The flag survives a later
-- unblock: only a new registration lists the instance again. The directory jobs remove marked rows.
CREATE FUNCTION "directory_revoke_blocked"() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    UPDATE "directory_entries" SET "revoked" = true, "updated_at" = now() WHERE "fqdn" = NEW."fqdn";
    RETURN NULL;
END
$$;

CREATE TRIGGER "tr_directory_revoke_blocked" AFTER INSERT OR UPDATE OF "blocked" ON "federation_peers"
    FOR EACH ROW WHEN (NEW."blocked") EXECUTE FUNCTION "directory_revoke_blocked"();
