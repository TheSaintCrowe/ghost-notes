import { MainWindow } from "./components/MainWindow";
import { NoteWindow } from "./components/NoteWindow";
import { QuickWindow } from "./components/QuickWindow";

const params = new URLSearchParams(window.location.search);

export default function App() {
  switch (params.get("view")) {
    case "note":
      return <NoteWindow id={params.get("id") ?? ""} />;
    case "quick":
      return <QuickWindow appId={params.get("app") ?? ""} />;
    default:
      return <MainWindow go={params.get("go") ?? "notes"} />;
  }
}
