import { useEffect, useState } from "react";
import { AlertCircle, CheckCircle2, Send, Settings, X } from "lucide-react";
import { commands, type FeedbackCategory } from "../bindings";

interface FeedbackModalProps {
  open: boolean;
  webhookConfigured: boolean;
  onClose: () => void;
  onOpenSettings: () => void;
  onToast: (msg: string) => void;
}

const CATEGORIES: Array<{ id: FeedbackCategory; label: string }> = [
  { id: "bug", label: "Bug" },
  { id: "feature", label: "Feature" },
  { id: "ui", label: "UI / UX" },
  { id: "data", label: "Data" },
  { id: "other", label: "Other" },
];

export function FeedbackModal({
  open,
  webhookConfigured,
  onClose,
  onOpenSettings,
  onToast,
}: FeedbackModalProps) {
  const [category, setCategory] = useState<FeedbackCategory>("bug");
  const [author, setAuthor] = useState("");
  const [message, setMessage] = useState("");
  const [includeDiagnostics, setIncludeDiagnostics] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [sent, setSent] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    setSent(false);
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open) return null;

  const handleSubmit = async (e?: React.FormEvent) => {
    e?.preventDefault();
    const trimmed = message.trim();
    if (!trimmed) {
      setError("Please describe your feedback first.");
      return;
    }

    setSubmitting(true);
    setError(null);
    try {
      await commands.submitFeedback({
        category,
        message: trimmed,
        author: author.trim() || null,
        includeDiagnostics,
      });
      setSent(true);
      setMessage("");
      onToast("Feedback sent to Discord");
      setTimeout(() => {
        onClose();
      }, 900);
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-xs"
      onClick={onClose}
    >
      <div
        className="w-full max-w-[460px] rounded-2xl border border-white/[0.1] bg-[#131317] shadow-2xl animate-fade"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-white/[0.06] px-5 py-3.5">
          <div>
            <h2 className="text-sm font-semibold text-white">Send Feedback</h2>
            <p className="text-[11.5px] text-[#71717a]">
              Posted directly to the diff Discord server.
            </p>
          </div>
          <button
            onClick={onClose}
            className="flex h-7 w-7 items-center justify-center rounded-md text-[#71717a] hover:bg-white/[0.06] hover:text-white"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-4 p-5">
          {!webhookConfigured && (
            <div className="flex items-start gap-2.5 rounded-lg border border-[#e6b968]/30 bg-[#e6b968]/10 px-3 py-2.5 text-[11.5px] text-[#f3d49b]">
              <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <div className="space-y-1">
                <div>
                  No custom Discord webhook configured in Settings yet. If this build has no built-in webhook, add it first.
                </div>
                <button
                  type="button"
                  onClick={() => {
                    onClose();
                    onOpenSettings();
                  }}
                  className="inline-flex items-center gap-1 font-medium text-white underline underline-offset-2"
                >
                  <Settings className="h-3 w-3" /> Open Settings
                </button>
              </div>
            </div>
          )}

          <div>
            <div className="mb-1.5 text-[11.5px] font-medium text-[#a1a1aa]">Category</div>
            <div className="flex flex-wrap gap-1.5">
              {CATEGORIES.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  onClick={() => setCategory(c.id)}
                  className={`rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors ${
                    category === c.id
                      ? "border-white/25 bg-[#23232a] text-white"
                      : "border-white/[0.07] bg-[#16161b] text-[#8e8e98] hover:text-white"
                  }`}
                >
                  {c.label}
                </button>
              ))}
            </div>
          </div>

          <div>
            <label className="mb-1.5 block text-[11.5px] font-medium text-[#a1a1aa]">
              Your name <span className="text-[#52525b]">(optional)</span>
            </label>
            <input
              type="text"
              value={author}
              onChange={(e) => setAuthor(e.target.value)}
              placeholder="e.g. Janek"
              maxLength={80}
              className="w-full rounded-lg border border-white/[0.08] bg-[#0e0e10] px-3 py-1.5 text-xs text-[#f2f2f3] placeholder:text-[#52525b] outline-none focus:border-white/25"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-[11.5px] font-medium text-[#a1a1aa]">
              Message
            </label>
            <textarea
              value={message}
              onChange={(e) => setMessage(e.target.value)}
              onKeyDown={(e) => {
                if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                  void handleSubmit();
                }
              }}
              placeholder="What happened, or what would you like to improve?"
              rows={4}
              maxLength={4000}
              className="w-full resize-none rounded-lg border border-white/[0.08] bg-[#0e0e10] px-3 py-2 text-xs text-[#f2f2f3] placeholder:text-[#52525b] outline-none focus:border-white/25"
            />
          </div>

          <label className="flex cursor-pointer items-center gap-2 text-[11.5px] text-[#a1a1aa]">
            <input
              type="checkbox"
              checked={includeDiagnostics}
              onChange={(e) => setIncludeDiagnostics(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-white/20 bg-[#0e0e10] accent-[#f2f2f3]"
            />
            Include diagnostics (version, patch, phase, LCU status, OS)
          </label>

          {error && (
            <div className="rounded-lg border border-[#e57373]/30 bg-[#e57373]/10 px-3 py-2 text-[11.5px] text-[#f4a7a7]">
              {error}
            </div>
          )}

          {sent && (
            <div className="flex items-center gap-2 rounded-lg border border-[#4ade80]/30 bg-[#4ade80]/10 px-3 py-2 text-[11.5px] text-[#86efac]">
              <CheckCircle2 className="h-3.5 w-3.5" />
              Sent! Thanks for the feedback.
            </div>
          )}

          <div className="flex items-center justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={onClose}
              className="h-8 rounded-lg border border-white/[0.08] bg-[#18181e] px-3 text-xs font-medium text-[#a1a1aa] hover:text-white"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={submitting || !message.trim()}
              className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[#f2f2f3] px-3.5 text-xs font-semibold text-[#0e0e10] hover:bg-white disabled:opacity-40"
            >
              <Send className="h-3.5 w-3.5" />
              {submitting ? "Sending..." : "Send"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
