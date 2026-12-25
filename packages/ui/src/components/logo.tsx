// Chorus (DS-19). A horizontal shear keeps the centre of each ellipse on the same line.
import { cn } from "@tonaris/ui/lib/utils";
function Logo({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 136 100"
      fill="currentColor"
      aria-hidden
      focusable="false"
      data-slot="logo"
      className={cn("aspect-[34/25] h-4 w-auto shrink-0", className)}
    >
      <g transform="matrix(1 0 -.243 1 12.15 0)">
        <ellipse cx="10" cy="50" rx="7.3" ry="20" />
        <ellipse cx="34.5" cy="50" rx="11" ry="36" />
        <ellipse cx="68" cy="50" rx="16.4" ry="49" />
        <ellipse cx="101.5" cy="50" rx="11" ry="36" />
        <ellipse cx="126" cy="50" rx="7.3" ry="20" />
      </g>
    </svg>
  );
}

/** The mark and the name: `brand` in the sidebar and on guest pages, `page` above the sign-in card. */
function Wordmark({ size = "brand", className }: { size?: "brand" | "page"; className?: string }) {
  return (
    <span
      className={cn(
        "inline-flex items-center gap-[0.3em] font-[665] tracking-[-0.05em] text-fg-primary",
        size === "page" ? "text-page" : "text-brand",
        className,
      )}
    >
      <Logo className="h-[0.84em]" />
      Tonaris
    </span>
  );
}

export { Logo, Wordmark };
