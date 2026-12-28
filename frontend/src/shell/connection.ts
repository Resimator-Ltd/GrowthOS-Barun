import { createContext, useContext } from 'react';

/** Whether the server answers, for every page in the shell. */
export interface Connection {
  /** When the last answer came, if the ones after it did not. */
  lostSince: Date | null;
  tryAgain: () => void;
}

export const ConnectionContext = createContext<Connection | null>(null);

export function useConnection(): Connection {
  const connection = useContext(ConnectionContext);
  if (!connection) throw new Error('this page is not in the shell');
  return connection;
}
