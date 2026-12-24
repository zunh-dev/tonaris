ALTER TABLE "view_prefs" ADD COLUMN "header_album_id" uuid;--> statement-breakpoint
ALTER TABLE "view_prefs" ADD COLUMN "header_position" integer;--> statement-breakpoint
ALTER TABLE "view_prefs" ADD COLUMN "header_quiet" boolean;