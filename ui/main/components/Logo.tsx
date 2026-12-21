/**
 * The mark: yin and yang, only the two fishes, each with a dot of the other. The same drawing as
 * the app icon (scripts/render-icon.py): the light fish takes the text colour, the dark one a grey
 * that still stands out from the dark ground.
 */
export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg className="logo" width={size} height={size} viewBox="0 0 100 100" aria-hidden="true">
      <circle cx="50" cy="50" r="50" fill={DARK} />
      <path d="M50 0A50 50 0 0 1 50 100A25 25 0 0 1 50 50A25 25 0 0 0 50 0Z" fill="currentColor" />
      <circle cx="50" cy="75" r="6.5" fill={DARK} />
      <circle cx="50" cy="25" r="6.5" fill="currentColor" />
    </svg>
  );
}

const DARK = '#3a3b40';
