import React from "react";

export const StartupToastView: React.FC = () => {
  return (
    <div className="w-full h-full flex items-center justify-center select-none pointer-events-none">
      <div className="rounded-full bg-[#101522]/92 backdrop-blur-md border border-white/15 shadow-[0_8px_24px_rgba(0,0,0,0.65)] px-4 py-1.5 flex items-center gap-2">
        <span className="w-2 h-2 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]" />
        <span className="text-[11.5px] font-semibold tracking-wide text-white">
          FloatingAX <span className="text-emerald-300 font-bold">ON</span>
        </span>
      </div>
    </div>
  );
};
