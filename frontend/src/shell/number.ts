/** Reads a whole number above 0. Spaces and commas are taken only between thousands, because anywhere else a
 * comma can be the one of a fraction. */
export function wholeNumber(written: string): number | null {
  const digits = written.trim();
  const isWhole = /^(\d+|\d{1,3}(,\d{3})+|\d{1,3}(\s\d{3})+)$/.test(digits);
  const number = isWhole ? Number(digits.replace(/[\s,]/g, '')) : 0;
  return number > 0 ? number : null;
}
