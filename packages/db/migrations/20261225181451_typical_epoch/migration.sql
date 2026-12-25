ALTER TABLE "change_log" ADD COLUMN "batch_id" uuid;--> statement-breakpoint
ALTER TABLE "change_log" ADD COLUMN "history" jsonb;--> statement-breakpoint
CREATE INDEX "change_log_history_lookup" ON "change_log" ("account_id","entity",lower("entity_id"),"seq");