import { useRef, useState } from "react";
import { ListChecks } from "lucide-react";
import { addNote } from "../api";
import type { AppInfo, NoteColor, Settings } from "../types";
import { linesOf, noteStyle } from "../utils/looks";
import { AppPicker } from "./AppPicker";
import { ColorDots } from "./ColorDots";

export function Composer({
  settings,
  startWith,
  onDone,
  onCancel,
}: {
  settings: Settings;
  startWith?: AppInfo | null;
  onDone: (app: AppInfo) => void;
  onCancel: () => void;
}) {
  const [app, setApp] = useState<AppInfo | null>(startWith ?? null);
  const [text, setText] = useState("");
  const [color, setColor] = useState<NoteColor>(settings.defaultColor);
  const [checklist, setChecklist] = useState(false);
  const [once, setOnce] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const textRef = useRef<HTMLTextAreaElement | null>(null);

  const save = async () => {
    if (busy) return;
    if (!app) return setError("Pick an app first");
    if (!text.trim()) {
      textRef.current?.focus();
      return setError("Write something first");
    }
    setBusy(true);
    try {
      await addNote({ app, lines: linesOf(text.trimEnd()), checklist, color, once });
      onDone(app);
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <div
      data-testid="composer"
      className="h-full flex flex-col gap-3"
      onKeyDown={(e) => {
        if (e.key === "Escape") onCancel();
        else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) void save();
      }}
    >
      <AppPicker
        startWith={startWith}
        onError={setError}
        onPick={(a) => {
          setApp(a);
          setError(null);
          requestAnimationFrame(() => textRef.current?.focus());
        }}
      />
      <textarea
        ref={textRef}
        autoFocus={!!startWith}
        data-testid="composer-text"
        aria-label="Note"
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          setError(null);
        }}
        placeholder={checklist ? "One thing per line" : "Your note"}
        style={noteStyle(color, settings.look)}
        className="flex-1 min-h-[72px] w-full resize-none rounded-lg border px-3.5 py-3 text-[14px] leading-relaxed outline-none placeholder:text-[color:var(--soft)]"
      />
      <div className="flex items-center justify-between">
        <ColorDots value={color} onPick={setColor} />
        <button
          type="button"
          aria-pressed={checklist}
          data-testid="composer-checklist"
          onClick={() => setChecklist((c) => !c)}
          className={`h-7 px-2.5 rounded-md text-[12px] flex items-center gap-1.5 transition-colors ${
            checklist ? "bg-[#E2E8F0] text-[#0B0B0D] font-medium" : "text-[#B4B8C2] hover:bg-[#22222A]"
          }`}
        >
          <ListChecks className="w-3.5 h-3.5" />
          Checklist
        </button>
      </div>
      <div className="flex items-center gap-2">
        <label className="flex-1 flex items-center gap-2 text-[12.5px] text-[#B4B8C2] cursor-pointer">
          <input
            type="checkbox"
            data-testid="composer-once"
            checked={once}
            onChange={(e) => setOnce(e.target.checked)}
            className="accent-[#E2E8F0] w-3.5 h-3.5"
          />
          Only the next time I open it
        </label>
        <button
          type="button"
          onClick={onCancel}
          className="h-8 px-3 rounded-lg text-[12.5px] text-[#B4B8C2] hover:bg-[#22222A]"
        >
          Cancel
        </button>
        <button
          type="button"
          data-testid="composer-save"
          title="Ctrl+Enter"
          disabled={busy}
          onClick={() => void save()}
          className="h-8 px-3.5 rounded-lg bg-[#E2E8F0] hover:bg-white text-[12.5px] font-semibold text-[#0B0B0D] disabled:opacity-60"
        >
          Add note
        </button>
      </div>
      {error && (
        <p role="alert" data-testid="composer-error" className="-mt-1 text-[12px] text-[#FCA5A5]">
          {error}
        </p>
      )}
    </div>
  );
}
