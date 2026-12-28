// The shapes of the inbox, from the handoff notes of R1-Inbox. The server gets them in step 1.6. Then
// `just client` writes them into schema.d.ts, and this file goes. docs/architecture/api.md has them too.
import type { components } from './schema';

type Problem = components['schemas']['Problem'];

export type Choice = 'yes' | 'no';
export type QuestionFilter = 'money' | 'start' | 'access';

/** What a question is about: a business, or a place in the city such as the idea factory. */
export interface About {
  name: string;
  /** Its stage or its industry, in words. */
  note: string;
  health: 'Good' | 'Watch' | 'Act';
}

export interface Agent {
  name: string;
  role: string;
  face: string | null;
}

export interface OpenQuestion {
  id: string;
  filter: QuestionFilter | null;
  about: About;
  agent: Agent;
  question: string;
  why: string;
  yes: string;
  no: string;
  askedAt: string;
  /** Without one it waits as long as it takes. */
  expiresAt: string | null;
  /** A whole sentence that goes on after "With no answer," */
  ifNoAnswer: string;
}

/** A question whose time ran out in the last day. */
export interface ExpiredQuestion {
  id: string;
  about: About;
  expiredAt: string;
  /** Who asked what, and what was done. */
  text: string;
}

export interface AnsweredQuestion {
  id: string;
  about: About;
  /** What was decided, in a few words and without a full stop. */
  short: string;
  /** What was decided and what happens now, in whole sentences. */
  text: string;
  answeredAt: string;
  undoUntil: string;
}

/** One question with everything there is to decide it, whatever became of it. */
export interface WholeQuestion {
  id: string;
  about: About;
  agent: Agent;
  question: string;
  /** What a yes does, in one whole sentence. */
  recommendation: string;
  yes: string;
  no: string;
  why: string;
  cost: string;
  ifNoAnswer: string;
  askedAt: string;
  expiresAt: string | null;
  proof: { label: string; url: string; updatedAt: string }[];
  plan: { text: string; who: string; state: 'done' | 'doing' | 'next' }[];
  /** What came of the same question before, if it was ever asked. */
  lastTime: string | null;
  /** What "Always do this" would allow. Null when it may not be offered (R-05). */
  always: string | null;
  answered: (AnsweredQuestion & { choice: Choice; always: boolean }) | null;
  /** When its time ran out, and what was done then. */
  expired: { at: string; text: string } | null;
}

export interface Inbox {
  /** In the order of the page. */
  open: OpenQuestion[];
  expired: ExpiredQuestion[];
  /** Newest first. */
  answeredToday: AnsweredQuestion[];
  /** How many answers are kept as rules. */
  rules: number;
}

/** What Overview needs beside the inbox, in its first slice (step 1.10). */
export interface Facts {
  businesses: number;
  agentsWorking: number;
  /** The agent that plans the owner's day, once there is one. */
  chief: Agent | null;
}

interface Answers<Body> {
  responses: {
    200: { headers: Record<string, unknown>; content: { 'application/json': Body } };
    default: { headers: Record<string, unknown>; content: { 'application/problem+json': Problem } };
  };
}
interface One {
  parameters: { path: { id: string } };
}

export interface InboxPaths {
  '/api/v1/overview': { get: Answers<Facts> };
  '/api/v1/questions': { get: Answers<Inbox> };
  '/api/v1/questions/{id}': { get: One & Answers<WholeQuestion> };
  '/api/v1/questions/{id}/answer': {
    post: One &
      Answers<AnsweredQuestion> & {
        requestBody: { content: { 'application/json': { choice: Choice; always?: true } } };
      };
  };
  '/api/v1/questions/{id}/undo': { post: One & Answers<Inbox> };
}
