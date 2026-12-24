import { useCallback, useEffect, useRef, useState } from "react";
import { Check, EyeOff, Ghost, ListChecks, Minus, Palette, Plus, Trash2 } from "lucide-react";
import { changeNote, deleteNote, putNoteAway, thisWindow, useAppState, useNative, useNoteText } from "../api";
import type { Line, Note, NotePatch } from "../types";
import { isEmpty, noteStyle } from "../utils/looks";
import { ColorDots } from "./ColorDots";
import { NoteBody } from "./NoteBody";

export function NoteWindow({ id }: { id: string }) {
  const [all] = useAppState();
  const [note, setNote] = useState<Note | null>(null);
  const [options, setOptions] = useState(false);
  const [visible, setVisible] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const { pending, write: save, flush } = useNoteText(id, setError);
  const isNew = useRef<boolean | null>(null);

  useEffect(() => {
    const next = all?.data.notes.find((n) => n.id === id);
    if (!next) return;
    isNew.current ??= isEmpty(next);
    setNote({ ...next, lines: pending.current ?? next.lines });
  }, [all, id, pending]);

  useEffect(() => {
    const frame = requestAnimationFrame(() => setVisible(true));
    return () => cancelAnimationFrame(frame);
  }, []);
  useNative<boolean>("fade", setVisible);

  const change = useCallback(
    (patch: NotePatch) => {
      setNote((n) => n && { ...n, ...patch });
      changeNote(id, patch)
        .then(() => setError(null))
        .catch((e) => setError(String(e)));
    },
    [id]
  );

  const write = (lines: Line[], now: boolean) => {
    setNote((n) => n && { ...n, lines });
    save(lines, now);
  };

  if (!note || !all) return null;
  const { settings } = all;
  const button =
    "w-6 h-6 rounded-md flex items-center justify-center text-[color:var(--soft)] hover:text-[color:var(--ink)] hover:bg-[color:var(--press)]";

  return (
    <div
      data-testid="note"
      data-ghost={note.ghost}
      style={{
        ...noteStyle(note.color, settings.look, note.opacity),
        opacity: visible ? 1 : 0,
        transform: visible ? "none" : "translateY(5px)",
        transition: settings.fade ? "opacity 130ms ease-out, transform 130ms ease-out" : "none",
      }}
      className="group relative h-screen w-screen rounded-xl border flex flex-col overflow-hidden"
      onKeyDown={(e) => e.key === "Escape" && setOptions(false)}
    >
      <header
        data-testid="note-bar"
        onPointerDown={(e) => {
          if (e.button === 0 && !(e.target as HTMLElement).closest("button")) void thisWindow().startDragging();
        }}
        className="shrink-0 h-8 pl-3 pr-1 flex items-center gap-0.5 cursor-grab active:cursor-grabbing"
      >
        {note.ghost ? (
          <Ghost className="w-3.5 h-3.5 text-[color:var(--tone)]" aria-label="Clicks go through this note" />
        ) : (
          <span className="w-2 h-2 rounded-full bg-[color:var(--tone)]" />
        )}
        <span className="flex-1" />
        <div
          className={`flex items-center gap-0.5 transition-opacity ${
            options ? "" : "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100"
          }`}
        >
          <button
            type="button"
            className={button}
            title="Checklist"
            aria-label="Checklist"
            aria-pressed={note.checklist}
            data-testid="note-checklist"
            onClick={() => {
              flush();
              change({ checklist: !note.checklist });
            }}
          >
            <ListChecks className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            className={button}
            title="Color, size and see-through"
            aria-label="Color, size and see-through"
            aria-expanded={options}
            data-testid="note-options"
            onClick={() => setOptions((o) => !o)}
          >
            <Palette className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            className={button}
            title="Hide until I open the app again"
            aria-label="Hide until I open the app again"
            data-testid="note-away"
            onClick={() => {
              flush();
              void putNoteAway(id);
            }}
          >
            <EyeOff className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            className={button}
            title={isEmpty(note) ? "Delete this empty note" : "Done with this note"}
            aria-label={isEmpty(note) ? "Delete this empty note" : "Done with this note"}
            data-testid="note-done"
            onClick={() => {
              flush();
              if (isEmpty(note)) void deleteNote(id);
              else change({ done: true });
            }}
          >
            {isEmpty(note) ? <Trash2 className="w-3.5 h-3.5" /> : <Check className="w-4 h-4" />}
          </button>
        </div>
      </header>

      {options && (
        <div
          data-testid="note-panel"
          className="absolute z-10 top-8 inset-x-1.5 p-2 rounded-lg bg-[#131317] text-[#F0F2F5] border border-[#303039] shadow-[0_6px_18px_rgba(0,0,0,0.45)]"
        >
          <ColorDots value={note.color} onPick={(color) => change({ color })} />
          <div className="mt-1 flex items-center justify-between text-[11.5px] text-[#B4B8C2]">
            Text size
            <div className="flex items-center">
              {([-1, 1] as const).map((step) => (
                <button
                  key={step}
                  type="button"
                  aria-label={step < 0 ? "Smaller text" : "Bigger text"}
                  title={step < 0 ? "Smaller text" : "Bigger text"}
                  data-testid={step < 0 ? "note-smaller" : "note-bigger"}
                  onClick={() => change({ fontSize: Math.max(10, Math.min(28, note.fontSize + step * 2)) })}
                  className="w-6 h-6 rounded-md hover:bg-[#26262E] flex items-center justify-center"
                >
                  {step < 0 ? <Minus className="w-3 h-3" /> : <Plus className="w-3 h-3" />}
                </button>
              ))}
            </div>
          </div>
          <label className="mt-1.5 flex items-center gap-2 text-[11.5px] text-[#B4B8C2]">
            See-through
            <input
              type="range"
              min={20}
              max={100}
              step={5}
              data-testid="note-opacity"
              value={120 - note.opacity}
              onChange={(e) => change({ opacity: 120 - Number(e.target.value) })}
              className="flex-1 min-w-0 accent-[#E2E8F0]"
            />
          </label>
          <button
            type="button"
            data-testid="note-ghost"
            onClick={() => {
              setOptions(false);
              change({ ghost: true });
            }}
            className="mt-1.5 w-full h-7 rounded-md bg-[#22222A] hover:bg-[#2B2B34] text-[11.5px] flex items-center justify-center gap-1.5"
          >
            <Ghost className="w-3.5 h-3.5" />
            Click through it
            {settings.hotkeys.toggleGhost && <span className="text-[#8E939E]">{settings.hotkeys.toggleGhost} to undo</span>}
          </button>
        </div>
      )}

      <NoteBody
        lines={note.lines}
        checklist={note.checklist}
        fontSize={note.fontSize}
        autoFocus={!!isNew.current}
        onChange={write}
      />
      {error && (
        <p role="alert" className="shrink-0 px-3 py-1 text-[11px] bg-[#3B1E22] text-[#FCA5A5]">
          {error}
        </p>
      )}
      <div
        aria-hidden="true"
        data-testid="note-resize"
        onPointerDown={(e) => {
          e.preventDefault();
          void thisWindow().startResizeDragging("SouthEast");
        }}
        className="absolute right-0 bottom-0 w-4 h-4 cursor-nwse-resize"
      />
    </div>
  );
}
