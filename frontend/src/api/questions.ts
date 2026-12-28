import type { components } from './schema';

type Schemas = components['schemas'];

// Short names for what the server sends about questions. docs/architecture/api.md says what each means.
export type Choice = Schemas['Choice'];
export type QuestionFilter = Schemas['QuestionFilter'];
export type About = Schemas['About'];
export type OpenQuestion = Schemas['OpenQuestion'];
export type ExpiredQuestion = Schemas['ExpiredQuestion'];
export type AnsweredQuestion = Schemas['AnsweredQuestion'];
export type WholeQuestion = Schemas['WholeQuestion'];
export type Inbox = Schemas['Inbox'];
/** What Overview says beside the inbox. */
export type Facts = Schemas['Overview'];
