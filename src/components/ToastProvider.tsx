import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

type ToastTone = "success" | "error";

type ToastOptions = {
  tone: ToastTone;
  message: string;
  durationMs?: number;
};

type ToastState = ToastOptions & {
  id: number;
};

type ToastContextValue = {
  showToast: (options: ToastOptions) => void;
  clearToast: () => void;
};

const ToastContext = createContext<ToastContextValue | null>(null);

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toast, setToast] = useState<ToastState | null>(null);

  useEffect(() => {
    if (!toast) {
      return;
    }

    const timeoutId = window.setTimeout(() => {
      setToast((current) => (current?.id === toast.id ? null : current));
    }, toast.durationMs ?? 2500);

    return () => window.clearTimeout(timeoutId);
  }, [toast]);

  const value = useMemo<ToastContextValue>(
    () => ({
      showToast: ({ durationMs, message, tone }) => {
        setToast({
          id: Date.now(),
          tone,
          message,
          durationMs,
        });
      },
      clearToast: () => setToast(null),
    }),
    []
  );

  return (
    <ToastContext.Provider value={value}>
      {children}
      <div className="global-toast-layer" aria-live="polite" aria-atomic="true">
        {toast ? (
          <div className={`global-toast ${toast.tone}`}>{toast.message}</div>
        ) : null}
      </div>
    </ToastContext.Provider>
  );
}

export function useToast() {
  const context = useContext(ToastContext);
  if (!context) {
    throw new Error("useToast must be used within ToastProvider");
  }
  return context;
}

export type { ToastOptions, ToastTone };
