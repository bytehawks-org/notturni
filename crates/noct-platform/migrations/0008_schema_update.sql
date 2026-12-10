-- noct: generato da `noct-ctl migrate generate` — modulo=platform versione=8
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- platform_config.audit_retention_days: cambia il default
ALTER TABLE "platform_config" ALTER COLUMN "audit_retention_days" SET DEFAULT 35;

-- aggiunge colonna platform_config.audit_archive_retention_days
ALTER TABLE "platform_config" ADD COLUMN "audit_archive_retention_days" integer NOT NULL DEFAULT 365;

-- installazioni rimaste al vecchio default (105 giorni): nuovo default 35 giorni "hot";
-- un valore scelto dall'amministratore resta invariato
UPDATE "platform_config" SET "audit_retention_days" = 35 WHERE "audit_retention_days" = 105;
