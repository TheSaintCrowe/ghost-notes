import { useEffect, useRef } from "react";

export function Dialog({ children, onClose, label }: { children: React.ReactNode; onClose: () => void; label: string }) {
  const ref = useRef<HTMLDialogElement | null>(null);
  useEffect(() => ref.current?.showModal(), []);
  return (
    <dialog
      ref={ref}
      aria-label={label}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      className="p-5 rounded-2xl bg-[#131317] border border-[#303039] text-[#F2F3F5] backdrop:bg-black/60"
    >
      {children}
    </dialog>
  );
}
