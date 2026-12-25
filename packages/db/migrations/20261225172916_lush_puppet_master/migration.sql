CREATE TABLE "proposals" (
	"id" uuid PRIMARY KEY,
	"grant_id" uuid NOT NULL,
	"changes" jsonb NOT NULL,
	"view" jsonb NOT NULL,
	"expires_at" timestamp(3) with time zone NOT NULL,
	"created_at" timestamp(3) with time zone DEFAULT now() NOT NULL,
	"updated_at" timestamp(3) with time zone DEFAULT now() NOT NULL
);
--> statement-breakpoint
CREATE INDEX "proposals_grant_id_index" ON "proposals" ("grant_id");--> statement-breakpoint
CREATE INDEX "proposals_expires_at_index" ON "proposals" ("expires_at");--> statement-breakpoint
ALTER TABLE "proposals" ADD CONSTRAINT "proposals_grant_id_oauth_consent_id_fkey" FOREIGN KEY ("grant_id") REFERENCES "oauth_consent"("id") ON DELETE CASCADE;