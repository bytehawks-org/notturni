-- Drops the unused one-step sign-up columns (owner approved, 2026-12-01).
-- Pending rows live 30 minutes and hold only throwaway data, so nothing of value is lost.
ALTER TABLE "reader_signups" DROP COLUMN IF EXISTS "username";
ALTER TABLE "reader_signups" DROP COLUMN IF EXISTS "hashed_password";
