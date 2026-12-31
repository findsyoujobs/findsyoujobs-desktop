export const pill = "min-h-[30px] rounded-full px-3 font-semibold";

export function chosen(on: boolean, words = "text-accText"): string {
  return on ? `bg-accSoft ${words}` : "bg-fill text-ink2";
}
