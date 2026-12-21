import type { ReactNode } from 'react';

interface Props {
  title: ReactNode;
  lead?: ReactNode;
  /** Controls at the right of the title. */
  aside?: ReactNode;
}

export function PageHeader({ title, lead, aside }: Props) {
  return (
    <header className="page-head">
      <div>
        <h1 className="page-title">{title}</h1>
        {lead && <p className="lead">{lead}</p>}
      </div>
      {aside}
    </header>
  );
}
