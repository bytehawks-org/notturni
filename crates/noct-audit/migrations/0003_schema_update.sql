-- noct: generato da `noct-ctl migrate generate` — modulo=audit versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna audit_archive_runs.purged_at
ALTER TABLE "audit_archive_runs" ADD COLUMN "purged_at" timestamptz;
