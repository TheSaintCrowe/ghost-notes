import { closeQuick, useAppState } from "../api";
import { Composer } from "./Composer";

export function QuickWindow({ appId }: { appId: string }) {
  const [all] = useAppState();
  return (
    <div className="h-screen bg-[#111116] border border-[#303039] flex flex-col">
      <header data-tauri-drag-region className="shrink-0 h-11 px-4 flex items-center text-[13.5px] font-semibold">
        New note
      </header>
      <div className="flex-1 min-h-0 px-4 pb-4">
        {all && (
          <Composer
            settings={all.settings}
            startWith={all.data.apps[appId]}
            onDone={() => void closeQuick()}
            onCancel={() => void closeQuick()}
          />
        )}
      </div>
    </div>
  );
}
