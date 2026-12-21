import type { ReactNode } from 'react';

interface Props {
  /** Id for the title, so the control can point at it with aria-labelledby. */
  id: string;
  title: ReactNode;
  note?: ReactNode;
  children: ReactNode;
}

/** One setting: what it is and what it does on the left, its control on the right. */
export function Row({ id, title, note, children }: Props) {
  return (
    <div className="row">
      <div className="row-text">
        <h3 id={id}>{title}</h3>
        {note && <p>{note}</p>}
      </div>
      <div className="row-control">{children}</div>
    </div>
  );
}
