-- noct: generato da `noct-ctl migrate generate` — modulo=federation versione=7
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna federation_peers.dnssec
ALTER TABLE "federation_peers" ADD COLUMN "dnssec" boolean;
