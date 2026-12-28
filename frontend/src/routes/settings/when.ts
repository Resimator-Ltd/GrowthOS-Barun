import { en } from '../../messages/en';
import { fullDate, timeOf } from '../../shell/when';

/** "at 10:26" today, and with the day when it was another one. */
export function since(time: string, now: Date): string {
  const day = fullDate(new Date(time));
  return day === fullDate(now) ? en.stop.at(timeOf(time)) : en.stop.on(day, timeOf(time));
}
