-- noct: generato da `noct-ctl migrate generate` — modulo=platform versione=7
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna platform_config.reader_signup_enabled
ALTER TABLE "platform_config" ADD COLUMN "reader_signup_enabled" boolean NOT NULL DEFAULT false;
