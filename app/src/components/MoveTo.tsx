import { addApp, changeNote } from "../api";
import type { Note } from "../types";
import { AppPicker } from "./AppPicker";

export function MoveTo({ note, showMessage, onClose }: { note: Note; showMessage: (m: string) => void; onClose: () => void }) {
  return (
    <AppPicker
      onError={showMessage}
      onPick={(app) => {
        if (!app) return;
        addApp(app)
          .then(() => changeNote(note.id, { appId: app.id }))
          .then(() => showMessage(`Moved to ${app.name}`))
          .catch((e) => showMessage(String(e)))
          .finally(onClose);
      }}
    />
  );
}
