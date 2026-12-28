import { execFileSync } from 'node:child_process';

declare const process: { env: Record<string, string | undefined> };

/** Lets the agent of crates/connect/examples/scripted_agent.rs do something. Gives what it says, line by
 * line. */
function agent(...args: string[]): string[] {
  const said = execFileSync('../target/debug/examples/scripted_agent', args, {
    encoding: 'utf8',
    env: {
      ...process.env,
      // The one of scripts/e2e-server.sh.
      GROWTHOS_DATABASE_URL: 'postgres://growthos@127.0.0.1:24682/growthos_e2e',
    },
  });
  return said.split('\n').filter((line) => line !== '');
}

/** Proposes a payment, and says what the gate made of it. */
export const propose = (key: string) => agent('propose', key);

/** Does what is due in so many minutes, and says what the payment service was told. */
export const workIn = (minutes: number) => agent('work', String(minutes));

/** What the log says about a payment, the oldest first. */
export const log = (key: string) => agent('log', key);
