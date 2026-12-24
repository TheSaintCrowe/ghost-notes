import { useEffect, useState } from "react";
import { appIcon } from "../api";

export function AppIcon({ app, size = 20 }: { app: { name: string; exe: string }; size?: number }) {
  const [icon, setIcon] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    setIcon(null);
    if (app.exe) void appIcon(app.exe).then((i) => active && setIcon(i));
    return () => {
      active = false;
    };
  }, [app.exe]);
  if (icon) return <img src={icon} width={size} height={size} alt="" draggable={false} className="shrink-0" />;
  return (
    <span
      aria-hidden="true"
      className="shrink-0 rounded-md bg-[#26262E] text-[#C3C7D0] font-semibold flex items-center justify-center uppercase"
      style={{ width: size, height: size, fontSize: size * 0.5 }}
    >
      {app.name.slice(0, 1)}
    </span>
  );
}
