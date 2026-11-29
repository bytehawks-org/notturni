-- noct: generato da `noct-ctl migrate generate` — modulo=newsletter versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna newsletter_platform_settings.custom_smtp_plaintext_allowed
ALTER TABLE "newsletter_platform_settings" ADD COLUMN "custom_smtp_plaintext_allowed" boolean NOT NULL DEFAULT false;
