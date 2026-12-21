import { useId, type ReactNode } from 'react';

interface Props {
  title?: ReactNode;
  /** A line or two under the title, before the card. */
  note?: ReactNode;
  /** Something small at the right of the title: a count, a time. */
  aside?: ReactNode;
  /** Padding inside the card, for content that is not rows. */
  pad?: boolean;
  className?: string;
  children: ReactNode;
}

/**
 * A small heading over a rounded card. The two are siblings rather than one box, so each
 * fades in on its own (see the note on .flow in layout.css).
 */
export function Section({ title, note, aside, pad, className, children }: Props) {
  const id = useId();
  return (
    <>
      {title && <SectionHead id={id} title={title} note={note} aside={aside} />}
      <section className={['card', pad ? 'pad' : 'list', className].filter(Boolean).join(' ')} aria-labelledby={title ? id : undefined}>
        {children}
      </section>
    </>
  );
}

export function SectionHead({ id, title, note, aside }: { id?: string; title: ReactNode; note?: ReactNode; aside?: ReactNode }) {
  return (
    <div className="section-head">
      <div>
        <h2 id={id}>{title}</h2>
        {note && <p className="section-note">{note}</p>}
      </div>
      {aside != null && <span className="section-aside num">{aside}</span>}
    </div>
  );
}
