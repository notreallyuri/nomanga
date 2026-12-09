export function SketchMark({ className = "h-5 w-5" }: { className?: string }) {
  return (
    <svg
      aria-hidden="true"
      className={className}
      fill="none"
      viewBox="0 0 24 24"
    >
      <path
        d="M3.2 4.6C8.8 3.9 15.2 4.4 20.6 3.9C21.1 9.5 20.4 14.9 20.9 19.7C15.1 20.3 9.2 19.6 3.5 20.1C2.9 14.8 3.6 9.6 3.2 4.6Z"
        stroke="currentColor"
        strokeLinecap="round"
        strokeLinejoin="round"
        strokeWidth="1.65"
      />
      <path
        d="M11.8 4.4C12.2 9.4 11.5 14.7 12.1 19.7"
        stroke="currentColor"
        strokeLinecap="round"
        strokeWidth="1.45"
      />
      <path
        d="M3.4 13.7C6.2 13.3 9.1 13.6 11.8 13.4"
        stroke="currentColor"
        strokeLinecap="round"
        strokeWidth="1.45"
      />
      <circle cx="16.4" cy="9.2" r="1.75" fill="var(--accent)" />
    </svg>
  );
}

export function SketchUnderline({
  className = "mt-1.5 h-3 w-48 text-accent",
}: {
  className?: string;
}) {
  return (
    <svg
      aria-hidden="true"
      className={className}
      fill="none"
      preserveAspectRatio="none"
      viewBox="0 0 220 14"
    >
      <path
        d="M3 9.5C52 3.8 118 11.2 164 5.8C185 3.4 204 5.9 217 7.6"
        stroke="currentColor"
        strokeLinecap="round"
        strokeWidth="2.4"
      />
      <path
        d="M12 12.1C74 7.8 132 12.4 198 8.9"
        opacity="0.45"
        stroke="currentColor"
        strokeLinecap="round"
        strokeWidth="1.4"
      />
    </svg>
  );
}

export function SketchDivider() {
  return (
    <div aria-hidden="true" className="my-2 flex items-center gap-4">
      <svg
        aria-hidden="true"
        className="h-3 w-full text-ink/35"
        fill="none"
        preserveAspectRatio="none"
        viewBox="0 0 400 8"
      >
        <path
          d="M0 4.2C85 2.6 190 5.4 285 3.6C330 2.8 368 4.6 400 3.9"
          stroke="currentColor"
          strokeLinecap="round"
          strokeWidth="1.2"
        />
      </svg>
      <svg
        aria-hidden="true"
        className="h-3.5 w-3.5 shrink-0 text-accent"
        fill="none"
        viewBox="0 0 16 16"
      >
        <path
          d="M8 1.5L9.7 6.3L14.5 8L9.7 9.7L8 14.5L6.3 9.7L1.5 8L6.3 6.3Z"
          fill="currentColor"
          opacity="0.85"
        />
      </svg>
      <svg
        aria-hidden="true"
        className="h-3 w-full text-ink/35"
        fill="none"
        preserveAspectRatio="none"
        viewBox="0 0 400 8"
      >
        <path
          d="M0 3.8C95 5.2 210 2.7 315 4.4C355 5.0 380 3.4 400 4.1"
          stroke="currentColor"
          strokeLinecap="round"
          strokeWidth="1.2"
        />
      </svg>
    </div>
  );
}

export function CornerTicks({ className = "" }: { className?: string }) {
  return (
    <div aria-hidden="true" className={`pointer-events-none ${className}`}>
      <span className="absolute -top-1.5 -left-1.5 h-3 w-3 border-ink/60 border-t-2 border-l-2" />
      <span className="absolute -top-1.5 -right-1.5 h-3 w-3 border-ink/60 border-t-2 border-r-2" />
      <span className="absolute -bottom-1.5 -left-1.5 h-3 w-3 border-ink/60 border-b-2 border-l-2" />
      <span className="absolute -right-1.5 -bottom-1.5 h-3 w-3 border-ink/60 border-r-2 border-b-2" />
    </div>
  );
}
