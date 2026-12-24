import { useEffect, useState } from "react";
import { Check, Ghost, RotateCcw, Trash2 } from "lucide-react";
import { useNoteText } from "../api";
import type { AppInfo, Note, NotePatch } from "../types";
import { noteStyle } from "../utils/looks";
import { AppIcon } from "./AppIcon";
import { NoteBody } from "./NoteBody";

export function NoteCard({
  note,
  app,
  look,
  onChange,
  onDelete,
  onMove,
}: {
  note: Note;
  app?: AppInfo;
  look: "dark" | "paper";
  onChange: (patch: NotePatch) => void;
  onDelete: () => void;
  onMove: () => void;
}) {
  const [lines, setLines] = useState(note.lines);
  const [error, setError] = useState<string | null>(null);
  const { pending, write, flush } = useNoteText(note.id, setError);
  useEffect(() => {
    if (!pending.current) setLines(note.lines);
  }, [note.lines, pending]);

  const tool =
    "h-7 min-w-7 px-1.5 rounded-md flex items-center justify-center gap-1 text-[12px] text-[color:var(--soft)] hover:text-[color:var(--ink)] hover:bg-[color:var(--press)]";
  return (
    <article
      data-testid="card"
      onBlur={flush}
      style={noteStyle(note.color, look)}
      className={`h-[210px] rounded-xl border flex flex-col ${note.done ? "opacity-70" : ""}`}
    >
      <header className="shrink-0 h-10 pl-3.5 pr-2 flex items-center gap-2">
        {app && <AppIcon app={app} size={16} />}
        <button
          type="button"
          title="Move it to another app"
          data-testid="card-app"
          onClick={onMove}
          className="min-w-0 truncate text-[12px] font-medium text-[color:var(--soft)] hover:text-[color:var(--ink)]"
        >
          {app?.name ?? "Unknown app"}
        </button>
        <span className="flex-1" />
        {note.once && !note.done && <span className="text-[11.5px] text-[color:var(--soft)] whitespace-nowrap">next time only</span>}
        {note.ghost && !note.done && (
          <button
            type="button"
            className={tool}
            title="Clicks go through it. Make it clickable again"
            aria-label="Make it clickable again"
            data-testid="card-unghost"
            onClick={() => onChange({ ghost: false })}
          >
            <Ghost className="w-3.5 h-3.5" />
          </button>
        )}
      </header>
      <NoteBody
        lines={lines}
        checklist={note.checklist}
        fontSize={13.5}
        onChange={(next, now) => {
          setLines([...next]);
          write(next, now);
        }}
      />
      <footer className="shrink-0 px-2 pb-2 flex items-center justify-end gap-0.5">
        {error && <span role="alert" className="flex-1 pl-1.5 truncate text-[11.5px] text-[#F87171]" title={error}>Not saved yet</span>}
        {note.done ? (
          <button type="button" className={tool} data-testid="card-restore" onClick={() => onChange({ done: false, once: false })}>
            <RotateCcw className="w-3.5 h-3.5" /> Bring back
          </button>
        ) : (
          <button type="button" className={tool} data-testid="card-done" onClick={() => onChange({ done: true })}>
            <Check className="w-3.5 h-3.5" /> Done
          </button>
        )}
        <button type="button" className={tool} title="Delete" aria-label="Delete" data-testid="card-delete" onClick={onDelete}>
          <Trash2 className="w-3.5 h-3.5" />
        </button>
      </footer>
    </article>
  );
}
