import type { Line, Note, NoteColor, Settings } from "../types";

export const COLORS: { id: NoteColor; name: string; tone: string; paper: string }[] = [
  { id: "ghost", name: "Ghost", tone: "#C9D3E0", paper: "#E9EDF3" },
  { id: "yellow", name: "Yellow", tone: "#F5C84B", paper: "#FCE9A2" },
  { id: "green", name: "Green", tone: "#4ECB8D", paper: "#C4F0D4" },
  { id: "blue", name: "Blue", tone: "#5AA9FA", paper: "#C6E0FD" },
  { id: "purple", name: "Purple", tone: "#A78BFA", paper: "#DDD3FC" },
  { id: "pink", name: "Pink", tone: "#F277B4", paper: "#FBCFE4" },
  { id: "red", name: "Red", tone: "#F2706B", paper: "#FBCBC8" },
];

export const toneOf = (c: NoteColor) => COLORS.find((x) => x.id === c) ?? COLORS[0];

export function noteStyle(color: NoteColor, look: Settings["look"], opacity = 100): React.CSSProperties {
  const { tone, paper } = toneOf(color);
  const solid = look === "paper" ? paper : `color-mix(in srgb, ${tone} 13%, #131317)`;
  return {
    "--tone": look === "paper" ? "#1B1B20" : tone,
    "--ink": look === "paper" ? "#1B1B20" : "#F0F2F5",
    "--soft": look === "paper" ? "rgba(27,27,32,0.6)" : "rgba(240,242,245,0.58)",
    "--press": look === "paper" ? "rgba(27,27,32,0.1)" : "rgba(255,255,255,0.09)",
    background: `color-mix(in srgb, ${solid} ${opacity}%, transparent)`,
    borderColor:
      look === "paper"
        ? `color-mix(in srgb, #1B1B20 ${Math.round(opacity * 0.16)}%, transparent)`
        : `color-mix(in srgb, ${tone} ${Math.round(opacity * 0.42)}%, transparent)`,
    color: "var(--ink)",
  } as React.CSSProperties;
}

export const textOf = (lines: Line[]) => lines.map((l) => l.text).join("\n");

export function linesOf(text: string, before: Line[] = []): Line[] {
  const ticked = new Map<string, number>();
  for (const l of before) if (l.done) ticked.set(l.text, (ticked.get(l.text) ?? 0) + 1);
  return text.split("\n").map((line) => {
    const left = ticked.get(line) ?? 0;
    if (left > 0) ticked.set(line, left - 1);
    return { text: line, done: left > 0 };
  });
}

export const isEmpty = (n: Pick<Note, "lines">) => n.lines.every((l) => !l.text.trim());
