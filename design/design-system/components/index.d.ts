// Growth OS components. Types as documentation: every component is on window.GrowthOS.
// Wrap your page in an element with the class "go".
import type { ReactNode, FC } from 'react';

export type HealthState = 'Good' | 'Watch' | 'Act';
export type AgentDoing = 'working' | 'talking' | 'looking' | 'walking' | 'waiting';
export type Choice = { value: string; label: string; note?: string };
export type MenuEntry = { id: string; icon: string; label: string; count?: number };
export type TalkLine = { name?: string; role?: string; face?: string; text: string; time?: string; step?: boolean; you?: boolean };
export type EventProps = { kind: 'call' | 'meeting' | 'event' | 'deadline'; title: string; /** minutes after midnight */ start: number; minutes?: number; who?: string; face?: string; note?: string; past?: boolean; onJoin?(): void };
export type FigureProps = { label: string; value: string; note?: string; meter?: { value: number; max?: number; label: string }; size?: 'lg'; name?: boolean; onOpen?(): void };

/** The portrait that stands for an agent everywhere: lists, talks, calls and the calendar. */
export const Face: FC<{ src?: string; name?: string; alt?: string; size?: "sm" | "md" | "lg" | "xl" }>;
/** A first name with the role in brackets, as in Maya (Manager). */
export const AgentName: FC<{ name: string; role: string }>;
/** What an agent is doing right now, as a dot and words. */
export const AgentState: FC<{ state: AgentDoing; children?: ReactNode }>;
/** One agent in a team list, with their task and a way to call them. */
export const AgentRow: FC<{ name: string; role: string; face?: string; task?: string; state?: AgentDoing; selected?: boolean; onSelect?(): void; onCall?(): void; children?: ReactNode }>;
/** The tag that floats over an agent in a room, with what they are saying. */
export const NameTag: FC<{ name: string; role: string; state?: AgentDoing; says?: string; looking?: boolean; onClick?(): void }>;
/** A conversation between agents, and with the owner. */
export const Talk: FC<{ topic?: string; live?: boolean; lines: TalkLine[]; outcome?: string }>;
/** One bar to ask a team a question or set what they focus on. */
export const AskBar: FC<{ mode?: "ask" | "focus"; onMode?(m: string): void; onSend?(mode: "ask" | "focus", text: string): void; placeholder?: string; suggestions?: string[] }>;
/** The next planned call, with its time and who is in it. */
export const NextCall: FC<{ time: string; title: string; who: string; day?: string; then?: string; onJoin?(): void; onCalendar?(): void }>;
/** A video call with one agent or all managers. */
export const CallView: FC<{ name: string; role: string; face?: string; elapsed?: string; caption?: string; self?: ReactNode; strip?: { name: string; face?: string }[]; voice?: boolean; camera?: boolean; onVoice?(): void; onCamera?(): void; onEnd?(): void; children?: ReactNode }>;
/** How many questions wait for the owner, in pink. */
export const Count: FC<{ value: number }>;
/** A decision an agent needs from the owner, with the reason and the answers. */
export const Question: FC<{ question?: string; why?: string; name?: string; role?: string; face?: string; yes?: string; no?: string; later?: string; wide?: boolean; onYes?(): void; onNo?(): void; onLater?(): void; answered?: string; onUndo?(): void }>;
/** An idea from the R&D team that stays a suggestion until the owner says yes. */
export const Suggestion: FC<{ kind: string; title: string; problem: string; gives: string; cost: string; you: string; name: string; role: string; face?: string; trial: string; state?: "try" | "save" | "no" | null; reason?: string; onChoose?(s: "try" | "save" | "no" | null): void; onReason?(r: string): void }>;
/** Keep, Watch or Drop for a business, with the reason. */
export const Verdict: FC<{ value: "Keep" | "Watch" | "Drop"; children?: ReactNode }>;
/** What the owner has to do, with questions first and deadlines after. */
export const TodoList: FC<{ items: { id: string | number; title: string; note?: string; question?: boolean; done?: boolean }[]; onToggle?(id: string | number): void; onOpen?(id: string | number): void }>;
/** The sign over a place in the city: headquarters, idea factory, production or an industry. */
export const PlaceSign: FC<{ icon: string; name: string; count?: number; note?: string; businesses?: { name: string; health: HealthState; running: string; count?: number }[]; onOpen?(): void; onBusiness?(name: string): void }>;
/** The small tag over one building when the owner is close to a district. */
export const BusinessTag: FC<{ name: string; health: HealthState; count?: number; onOpen?(): void }>;
/** One business in the list view: health, what it does, money, goal and team. */
export const BusinessCard: FC<{ name: string; health: HealthState; line: string; count?: number; figure?: string; figureNote?: string; goal?: { text: string; now: number; target: number }; running?: string; teams?: string; agent?: { name: string; face?: string; doing: string }; onOpen?(): void }>;
/** How many problems and ideas are at each step of the idea factory. */
export const IdeaBelt: FC<{ steps: { label: string; count: number; turn?: boolean }[] }>;
/** One idea with its score, and the choice to start it when it is ready. */
export const IdeaRow: FC<{ score: number; title: string; status: string; turn?: boolean; onStart?(): void; onNotNow?(): void }>;
/** Where a business is on the way from brief to growing, in seven parts. */
export const StageBar: FC<{ stage: 1 | 2 | 3 | 4 | 5 | 6 | 7; label?: boolean }>;
/** How a business is doing, as a shape and a word. */
export const Health: FC<{ state: HealthState; mark?: boolean; children?: ReactNode }>;
/** How many users are in one part of the world, on the world map. */
export const RegionTag: FC<{ name: string; users: number }>;
/** One number with what it is and what it means. */
export const Figure: FC<FigureProps>;
/** The four or eight numbers that matter most, on one quiet ground. */
export const FigureStrip: FC<{ items: FigureProps[]; columns?: number }>;
/** How much of something is used or reached. */
export const Meter: FC<{ value: number; max?: number; label: string; over?: boolean }>;
/** How far a team is toward its goal. */
export const GoalBar: FC<{ text: string; now: number; target: number; done?: string }>;
/** One gain or loss on a shared scale. Solid is earned and hatched is burned. */
export const MoneyBar: FC<{ value: number; min?: number; max?: number; label?: string }>;
/** What was left over in each of the last six months. */
export const MonthBars: FC<{ values: number[]; label?: string }>;
/** Things in order, best first or worst first, each with its bar. */
export const RankList: FC<{ items: { name: string; value: number; text?: string; bar?: number; note?: string; icon?: string; onOpen?(): void }[] }>;
/** Every business by industry, with money, trend and what to do about it. */
export const BusinessTable: FC<{ groups: { name: string; note?: string; rows: { name: string; about: string; months: number[]; in: number; out: number; verdict: "Keep" | "Watch" | "Drop"; why: string; onOpen?(): void }[] }[] }>;
/** One number over time. */
export const LineChart: FC<{ title: string; values: number[]; labels: string[]; max?: number; format?(v: number): string }>;
/** What a team plans to finish today, and who does it. */
export const PlanList: FC<{ items: { text: string; who: string; state: "done" | "doing" | "next" }[] }>;
/** What went well and what went wrong, side by side, with what was learned. */
export const Results: FC<{ wins: string[]; misses: { text: string; learned: string }[] }>;
/** The latest things agents did, newest first. */
export const Activity: FC<{ items: { name: string; role: string; doing: string; time: string }[] }>;
/** One entry in the calendar: a call, a meeting, an event or a deadline. */
export const CalendarEvent: FC<EventProps & { style?: object }>;
/** The owner's day by the hour, with the current time. */
export const DayPlan: FC<{ events: EventProps[]; from?: number; to?: number; now?: number }>;
/** Today as a short list, for side panels and phones. */
export const Agenda: FC<{ items: EventProps[] }>;
/** The owner's own notes. */
export const Notes: FC<{ items: { id: string | number; text: string }[]; onAdd?(text: string): void; onRemove?(id: string | number): void }>;
/** Choose one day, with days that hold something marked. */
export const DatePicker: FC<{ value?: string; today?: string; marked?: string[]; onChange?(date: string): void }>;
/** A press that does something, named by its outcome. */
export const Button: FC<{ variant?: "quiet" | "brand" | "turn" | "danger" | "plain"; size?: "sm"; icon?: string; busy?: boolean; disabled?: boolean; block?: boolean; href?: string; onClick?(): void; children: ReactNode }>;
/** A press with only an icon, for actions everyone knows. */
export const IconButton: FC<{ icon: string; label: string; variant?: "outline"; size?: "sm"; onClick?(): void }>;
/** A way to another page, inside a sentence. */
export const Link: FC<{ href: string; children: ReactNode }>;
/** The way back to where the owner came from. */
export const BackLink: FC<{ onClick?(): void; children: ReactNode }>;
/** One line or a few lines of text, with its label and help. */
export const Field: FC<{ label: string; hint?: string; error?: string; prefix?: string; suffix?: string; multiline?: boolean; [inputProperty: string]: unknown }>;
/** Filters the list below it as the owner types. */
export const SearchField: FC<{ label?: string; [inputProperty: string]: unknown }>;
/** Choose one from a list that is too long for tabs. */
export const Select: FC<{ label: string; options: Choice[]; value?: string; defaultValue?: string; hint?: string; defaultOpen?: boolean; onChange?(v: string): void }>;
/** One thing that is on or off when the form is saved. */
export const Checkbox: FC<{ label: string; note?: string; checked?: boolean; defaultChecked?: boolean; disabled?: boolean; onChange?(on: boolean): void }>;
/** Choose one of a few, all visible. */
export const RadioGroup: FC<{ label: string; options: Choice[]; value?: string; defaultValue?: string; onChange?(v: string): void }>;
/** A setting that works at once. */
export const Switch: FC<{ label: string; note?: string; on?: boolean; defaultOn?: boolean; onChange?(on: boolean): void }>;
/** Choose an amount where the feel matters more than the exact number. */
export const Slider: FC<{ label: string; min?: number; max?: number; step?: number; value?: number; defaultValue?: number; hint?: string; format?(v: number): string; onChange?(v: number): void }>;
/** The main menu on a computer. */
export const Sidebar: FC<{ items: MenuEntry[]; foot?: MenuEntry[]; current: string; tight?: boolean; onGo?(id: string): void; busy?: boolean }>;
/** The main menu on a phone. */
export const TabBar: FC<{ items: MenuEntry[]; current: string; onGo?(id: string): void }>;
/** Switch between a few views of the same thing. */
export const Tabs: FC<{ label: string; items: Choice[]; value?: string; defaultValue?: string; boxed?: boolean; onChange?(v: string): void }>;
/** Go anywhere, call anyone or ask, from the keyboard. */
export const CommandMenu: FC<{ items: { label: string; note?: string; icon?: string; face?: string }[]; autoFocus?: boolean; defaultQuery?: string; onPick?(item: object): void }>;
/** A short task that must be finished or left before going on. */
export const Dialog: FC<{ open: boolean; title: string; actions?: ReactNode; inline?: boolean; onClose?(): void; children: ReactNode }>;
/** The phone form of a dialog, from the bottom edge. */
export const Sheet: FC<{ open: boolean; title: string; actions?: ReactNode; inline?: boolean; onClose?(): void; children: ReactNode }>;
/** A few less common actions behind one button. */
export const Menu: FC<{ items: { label: string; icon?: string; danger?: boolean; onClick?(): void }[]; label?: string; icon?: string; defaultOpen?: boolean }>;
/** A few words that explain a control on hover or focus. */
export const Tooltip: FC<{ text: string; show?: boolean; children: ReactNode }>;
/** Says that something was done, and offers to undo it. */
export const Toast: FC<{ children: ReactNode; action?: string; onAction?(): void; onClose?(): void }>;
/** Something the owner should know about this page. */
export const Banner: FC<{ title: string; tone?: "info" | "watch" | "act" | "offline"; icon?: string; action?: string; onAction?(): void; children?: ReactNode }>;
/** What a page says before there is anything on it. */
export const EmptyState: FC<{ title: string; icon?: string; action?: string; onAction?(): void; children: ReactNode }>;
/** Holds the place of a list while it loads. */
export const Skeleton: FC<{ rows?: number; faces?: boolean }>;
/** Says what is being opened. */
export const Loader: FC<{ children?: ReactNode }>;
/** A white surface that floats over the city and holds sections. */
export const Panel: FC<{ label?: string; className?: string; style?: object; children: ReactNode }>;
/** A titled part of a panel or page, divided by a thin line. */
export const Section: FC<{ title?: string; note?: string; action?: ReactNode; children: ReactNode }>;
/** The top of a page: its name, its main numbers and its actions. */
export const PageHeader: FC<{ title: string; note?: string; back?: string; onBack?(): void; figures?: { label: string; value: string }[]; actions?: ReactNode }>;
/** One line in a list that opens something. */
export const ListRow: FC<{ title: string; note?: string; icon?: string; face?: string; end?: ReactNode; onClick?(): void }>;
/** Answers or details that open one at a time. */
export const Accordion: FC<{ items: { title: string; body: ReactNode }[]; defaultOpen?: number }>;
/** A short word that sorts or labels. */
export const Tag: FC<{ icon?: string; solid?: boolean; children: ReactNode }>;
/** A key on the keyboard. */
export const Kbd: FC<{ children: ReactNode }>;
/** What a team has spent of its budget this month. */
export const BudgetRow: FC<{ team: string; spent: number; budget: number; onChange?(): void }>;
/** One outside service, what it is used for and if it works. */
export const ConnectionRow: FC<{ name: string; used: string; state: "connected" | "expired" | "off"; onClick?(): void }>;
/** The galaxy: many dots around one centre. Never moves at 20px and below. */
export const Logo: FC<{ size?: number; motion?: 'open' | 'expand' | 'launch'; label?: string }>;
/** The product name, alone or with the logo. */
export const Wordmark: FC<{ size?: number; symbol?: boolean; motion?: 'open' | 'expand' | 'launch' }>;
/** One outline icon in the current text colour. */
export const Icon: FC<{ name: string; size?: number; label?: string; className?: string }>;
/** 4750 becomes €4,750 and a loss gets a real minus sign. */
export function euro(value: number, decimals?: number): string;
/** 545 minutes becomes 09:05. */
export function time(minutes: number): string;

export type NewsItem = { title: string; why: string; sources?: number };
export type MailItem = { id: string; from: string; about: string; reply?: string; done?: string };
export type ContentIdea = { id: string; topic: string; title: string; formats: { name: string; icon: string }[]; state?: 'Planned' | 'Dropped' };
export type Frame = string | { text: string; choice?: boolean };
export type ContentFormat = { id: string; name: string; icon: string; /** the button, named by its outcome */ yes?: string; text?: string; note?: string; frames?: Frame[]; tall?: boolean };
/** The news that matters to the owner, three times a day. */
export const NewsBrief: FC<{ lead: string; when?: string; groups: { title: string; items: NewsItem[] }[]; listening?: boolean; onListen?(): void }>;
/** The inbox in short: what needs an answer, what is good to know and what can wait. */
export const MailSummary: FC<{ waiting?: MailItem[]; know?: { from: string; about: string }[]; rest?: string; defaultOpen?: string; onSend?(id: string, text: string): void; onSkip?(id: string): void; onUndo?(id: string): void }>;
/** Ideas for posts, articles and videos, with the formats each one suits. */
export const IdeaPicker: FC<{ items: ContentIdea[]; label?: string; value?: string; defaultValue?: string; onChange?(id: string): void }>;
/** One idea in every format it suits, ready for the owner's yes. */
export const ContentDraft: FC<{ title: string; now?: string; you?: string; expected?: string; formats: ContentFormat[]; format?: string; defaultFormat?: string; onFormat?(id: string): void; done?: string; onYes?(format: string): void; onAll?(): void; onEdit?(format: string, text: string): void; onNo?(): void; onUndo?(): void }>;
/** The scenes of a video, or a set of slides, before anyone makes them. */
export const Storyboard: FC<{ frames: Frame[]; tall?: boolean }>;
/** One of the owner's own YouTube channels and how far its next video is. */
export const ChannelCard: FC<{ name: string; next: string; step?: 0 | 1 | 2 | 3; paused?: boolean | string; onPause?(): void; onCheck?(): void }>;
