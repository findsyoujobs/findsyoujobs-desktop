/** A day as "Nov 28", with its year when that is not this year. */
export function shortDay(language: string, at: number): string {
  const day = new Date(at);
  const year = day.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
  return new Intl.DateTimeFormat(language, { month: "short", day: "numeric", year }).format(day);
}

/** The day in the user's time zone as a date field holds it, such as "2026-11-28". */
export function fieldDay(day: Date): string {
  const [year, month, date] = [day.getFullYear(), day.getMonth() + 1, day.getDate()].map((part) => String(part).padStart(2, "0"));
  return `${year}-${month}-${date}`;
}

/** The first moment of a date field's day in the user's time zone. */
export function startOfDay(day: string): number {
  return new Date(`${day}T00:00`).getTime();
}
