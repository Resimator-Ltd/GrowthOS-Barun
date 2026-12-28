/** The owner lives there (docs/architecture/overview.md). */
const helsinki = { north: 60.17, east: 24.94 };

const sin = (degrees: number) => Math.sin((degrees * Math.PI) / 180);
const cos = (degrees: number) => Math.cos((degrees * Math.PI) / 180);
const degrees = (radians: number) => (radians * 180) / Math.PI;

/** Whether the sun is down in Helsinki, from sunset to sunrise. The short formula of the Astronomical
 * Almanac: it is right to about a minute, which is enough for a colour. */
export function isDark(now: Date): boolean {
  // Days since noon on 1 January 2000.
  const days = now.getTime() / 86_400_000 - 10_957.5;
  const anomaly = 357.529 + 0.98560028 * days;
  const longitude = 280.459 + 0.98564736 * days + 1.915 * sin(anomaly) + 0.02 * sin(2 * anomaly);
  const tilt = 23.439;
  const ascension = degrees(Math.atan2(cos(tilt) * sin(longitude), cos(longitude)));
  const declination = degrees(Math.asin(sin(tilt) * sin(longitude)));
  const turned = 280.46062 + 360.98564737 * days + helsinki.east - ascension;
  const height = degrees(
    Math.asin(
      sin(helsinki.north) * sin(declination) + cos(helsinki.north) * cos(declination) * cos(turned),
    ),
  );
  // The upper edge of the sun, with the light bent by the air.
  return height < -0.833;
}
