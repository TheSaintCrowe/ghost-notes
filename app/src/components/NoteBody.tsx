import { useLayoutEffect, useRef } from "react";
import { Check } from "lucide-react";
import type { Line } from "../types";
import { linesOf, textOf } from "../utils/looks";

export function NoteBody({
  lines,
  checklist,
  fontSize,
  autoFocus,
  onChange,
}: {
  lines: Line[];
  checklist: boolean;
  fontSize: number;
  autoFocus?: boolean;
  onChange: (lines: Line[], now: boolean) => void;
}) {
  const box = useRef<HTMLDivElement | null>(null);
  const cursor = useRef<[number, number] | null>(null);

  useLayoutEffect(() => {
    if (!cursor.current) return;
    const [line, at] = cursor.current;
    cursor.current = null;
    const el = box.current?.querySelectorAll<HTMLTextAreaElement>("textarea")[line];
    el?.focus();
    el?.setSelectionRange(at, at);
  });

  const style = { fontSize, lineHeight: 1.45 };
  if (!checklist) {
    return (
      <textarea
        data-testid="note-text"
        aria-label="Note"
        autoFocus={autoFocus}
        spellCheck={false}
        value={textOf(lines)}
        placeholder="Write something…"
        onChange={(e) => onChange(linesOf(e.target.value, lines), false)}
        style={style}
        className="flex-1 min-h-0 w-full px-3.5 pb-3 bg-transparent resize-none outline-none placeholder:text-[color:var(--soft)]"
      />
    );
  }

  const set = (i: number, line: Line) => lines.map((l, n) => (n === i ? line : l));
  const onKey = (e: React.KeyboardEvent<HTMLTextAreaElement>, i: number) => {
    const el = e.currentTarget;
    const at = el.selectionStart;
    if (e.key === "Enter") {
      const { text, done } = lines[i];
      const next = [...lines];
      next.splice(i, 1, { text: text.slice(0, at), done }, { text: text.slice(el.selectionEnd), done: false });
      cursor.current = [i + 1, 0];
      onChange(next, false);
    } else if (e.key === "Backspace" && at === 0 && el.selectionEnd === 0 && i > 0) {
      const next = [...lines];
      const above = next[i - 1];
      cursor.current = [i - 1, above.text.length];
      next.splice(i - 1, 2, { ...above, text: above.text + lines[i].text });
      onChange(next, false);
    } else if (e.key === "ArrowUp" && at === 0 && i > 0) {
      cursor.current = [i - 1, lines[i - 1].text.length];
      onChange(lines, false);
    } else if (e.key === "ArrowDown" && at === el.value.length && i < lines.length - 1) {
      cursor.current = [i + 1, 0];
      onChange(lines, false);
    } else return;
    e.preventDefault();
  };

  return (
    <div ref={box} data-testid="note-list" className="flex-1 min-h-0 overflow-y-auto px-3 pb-3" style={style}>
      {lines.map((line, i) => (
        <div key={i} className="flex items-start gap-2 py-[3px]">
          <button
            type="button"
            role="checkbox"
            aria-checked={line.done}
            aria-label={line.text || "Empty line"}
            data-testid="note-tick"
            onClick={() => onChange(set(i, { ...line, done: !line.done }), true)}
            className="shrink-0 w-4 h-4 rounded-[5px] border flex items-center justify-center"
            style={{
              marginTop: fontSize * 0.725 - 8,
              borderColor: "var(--tone)",
              background: line.done ? "var(--tone)" : "transparent",
            }}
          >
            {line.done && <Check className="w-3 h-3 invert" style={{ color: "var(--ink)" }} strokeWidth={3} />}
          </button>
          <div className="grid flex-1 min-w-0">
            <span aria-hidden="true" className="col-start-1 row-start-1 invisible whitespace-pre-wrap break-words">
              {line.text || " "}
            </span>
            <textarea
              rows={1}
              spellCheck={false}
              autoFocus={autoFocus && i === lines.length - 1}
              aria-label={`Line ${i + 1}`}
              value={line.text}
              placeholder={lines.length === 1 ? "First thing…" : ""}
              onChange={(e) => {
                const parts = e.target.value.split("\n");
                if (parts.length === 1) return onChange(set(i, { ...line, text: parts[0] }), false);
                const next = [...lines];
                next.splice(i, 1, ...parts.map((text, n) => ({ text, done: n === 0 && line.done })));
                cursor.current = [i + parts.length - 1, parts[parts.length - 1].length];
                onChange(next, false);
              }}
              onKeyDown={(e) => onKey(e, i)}
              className={`col-start-1 row-start-1 w-full h-full overflow-hidden bg-transparent resize-none outline-none break-words placeholder:text-[color:var(--soft)] ${
                line.done ? "line-through opacity-50" : ""
              }`}
            />
          </div>
        </div>
      ))}
    </div>
  );
}
