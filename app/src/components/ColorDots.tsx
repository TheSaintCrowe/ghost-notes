import type { NoteColor } from "../types";
import { COLORS } from "../utils/looks";

export function ColorDots({ value, onPick }: { value: NoteColor; onPick: (c: NoteColor) => void }) {
  return (
    <div className="flex items-center gap-1">
      {COLORS.map((c) => (
        <button
          key={c.id}
          type="button"
          title={c.name}
          aria-label={c.name}
          aria-pressed={value === c.id}
          data-testid={`color-${c.id}`}
          onClick={() => onPick(c.id)}
          className="w-6 h-6 rounded-full flex items-center justify-center"
        >
          <span
            className={`rounded-full transition-all ${value === c.id ? "w-[18px] h-[18px] ring-2 ring-white/80 ring-offset-2 ring-offset-[#131317]" : "w-4 h-4 hover:scale-110"}`}
            style={{ background: c.tone }}
          />
        </button>
      ))}
    </div>
  );
}
