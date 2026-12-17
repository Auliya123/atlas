import React, { useState, useEffect } from 'react';
import { X, FileText, AlertCircle, RefreshCw, Plus, User, Trash2 } from 'lucide-react';
import { api } from '../../services/api';
import { ConnectorInfo, GoogleAccountItem } from '../../types';

interface ConfigureGoogleSheetsModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSuccess: () => void;
  initialData?: ConnectorInfo | null;
}

const STORAGE_KEY = 'atlas_connected_google_accounts';

const getStoredAccounts = (): GoogleAccountItem[] => {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) return JSON.parse(raw);
  } catch (e) {}
  return [];
};

const saveStoredAccount = (email: string) => {
  if (!email || !email.trim()) return;
  const cleanEmail = email.trim();
  try {
    const prev = getStoredAccounts();
    const exists = prev.some((a) => a.email.toLowerCase() === cleanEmail.toLowerCase());
    if (!exists) {
      const updated = [...prev, { email: cleanEmail, is_default: prev.length === 0 }];
      localStorage.setItem(STORAGE_KEY, JSON.stringify(updated));
    }
  } catch (e) {}
};

export const extractSheetId = (input: string): string => {
  const trimmed = input.trim();
  if (!trimmed) return '';
  const urlMatch = trimmed.match(/docs\.google\.com\/spreadsheets\/d\/([a-zA-Z0-9_-]+)/);
  if (urlMatch && urlMatch[1]) {
    return urlMatch[1];
  }
  return trimmed;
};

export const parseSheetIdsInput = (rawInput: string): string[] => {
  if (!rawInput) return [];
  return rawInput
    .split(',')
    .map((item) => extractSheetId(item))
    .filter((id) => id.length > 0);
};

export const ConfigureGoogleSheetsModal: React.FC<ConfigureGoogleSheetsModalProps> = ({
  isOpen,
  onClose,
  onSuccess,
  initialData,
}) => {
  const [id, setId] = useState(initialData?.id || '');
  const [accounts, setAccounts] = useState<GoogleAccountItem[]>([]);
  const [selectedEmail, setSelectedEmail] = useState<string>(initialData?.email || '');
  const [sheetIdsInput, setSheetIdsInput] = useState<string>(
    initialData?.repos ? initialData.repos.join(', ') : ''
  );
  const [tabFilterInput, setTabFilterInput] = useState<string>(
    initialData?.tab_filter ? initialData.tab_filter.join(', ') : 'requirement, story'
  );
  const [isAuthorizing, setIsAuthorizing] = useState<boolean>(false);
  const [isSubmitting, setIsSubmitting] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  // Load accounts and pre-fill fields on mount or open
  useEffect(() => {
    if (!isOpen) return;

    if (initialData) {
      setId(initialData.id);
      setSelectedEmail(initialData.email || '');
      const rawSheets =
        initialData.sheet_ids && initialData.sheet_ids.length > 0
          ? initialData.sheet_ids
          : initialData.repos || [];
      setSheetIdsInput(rawSheets.join(', '));
      setTabFilterInput(
        initialData.tab_filter ? initialData.tab_filter.join(', ') : 'requirement, story'
      );
    } else {
      setId('');
      setSelectedEmail('');
      setSheetIdsInput('');
      setTabFilterInput('requirement, story');
    }

    const localAccs = getStoredAccounts();

    api.getGoogleAccounts()
      .then((fetchedAccounts) => {
        const accountMap = new Map<string, boolean>();
        localAccs.forEach((a) => accountMap.set(a.email, a.is_default));
        fetchedAccounts.forEach((a) => accountMap.set(a.email, a.is_default || accountMap.get(a.email) || false));
        if (initialData?.email) {
          accountMap.set(initialData.email, true);
        }

        const merged: GoogleAccountItem[] = Array.from(accountMap.entries()).map(([email, is_default], idx) => ({
          email,
          is_default: idx === 0 || is_default,
        }));

        setAccounts(merged);

        if (initialData?.email) {
          setSelectedEmail(initialData.email);
        } else if (merged.length > 0) {
          const defaultAcc = merged.find((a) => a.is_default) || merged[0];
          setSelectedEmail(defaultAcc.email);
        }
      })
      .catch(() => {
        if (initialData?.email || localAccs.length > 0) {
          const fallback = localAccs.length > 0
            ? localAccs
            : [{ email: initialData!.email, is_default: true }];
          setAccounts(fallback);
          setSelectedEmail(initialData?.email || fallback[0].email);
        }
      });
  }, [isOpen, initialData]);

  if (!isOpen) return null;

  const handleAddNewAccount = async () => {
    setError(null);
    setIsAuthorizing(true);
    try {
      const res = await api.startGoogleOAuth(id);
      const width = 550;
      const height = 650;
      const left = window.screenX + (window.outerWidth - width) / 2;
      const top = window.screenY + (window.outerHeight - height) / 2;

      const popup = window.open(
        res.auth_url,
        'Google OAuth Login',
        `width=${width},height=${height},left=${left},top=${top}`
      );

      const messageListener = (event: MessageEvent) => {
        if (event.data && event.data.type === 'GOOGLE_OAUTH_SUCCESS') {
          const authEmail = event.data.email;
          if (authEmail) {
            saveStoredAccount(authEmail);
            setAccounts((prev) => {
              const isFirst = prev.length === 0;
              const exists = prev.some((a) => a.email.toLowerCase() === authEmail.toLowerCase());
              if (!exists) {
                return [...prev, { email: authEmail, is_default: isFirst }];
              }
              return prev;
            });
            setSelectedEmail(authEmail);
          }
          setIsAuthorizing(false);
          window.removeEventListener('message', messageListener);
        }
      };
      window.addEventListener('message', messageListener);

      const checkPopup = setInterval(() => {
        if (popup && popup.closed) {
          clearInterval(checkPopup);
          setIsAuthorizing(false);
        }
      }, 1000);
    } catch (err: any) {
      setError(err.message || 'Failed to initiate Google OAuth authorization flow.');
      setIsAuthorizing(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    const trimmedId = id.trim();
    if (!trimmedId) {
      setError('Connector ID is required.');
      return;
    }
    if (!/^[a-zA-Z0-9_-]+$/.test(trimmedId)) {
      setError('Connector ID must be alphanumeric and may include hyphens or underscores.');
      return;
    }

    const finalEmail = selectedEmail.trim();
    if (!finalEmail) {
      setError('Please select or connect a Google Account.');
      return;
    }

    const parsedSheetIds = parseSheetIdsInput(sheetIdsInput);
    if (parsedSheetIds.length === 0) {
      setError('Please provide at least one valid Google Sheet ID or URL.');
      return;
    }

    const parsedTabFilters = tabFilterInput
      .split(',')
      .map((t) => t.trim())
      .filter((t) => t.length > 0);

    saveStoredAccount(finalEmail);

    setIsSubmitting(true);

    try {
      // Validate against existing connectors list before sending
      const existingConnectors = await api.getConnectors().catch(() => []);
      const match = existingConnectors.find((c) => c.id === trimmedId);
      if (match && match.provider === 'google_sheets') {
        const existingSheets = [...(match.repos || [])].sort();
        const newSheets = [...parsedSheetIds].sort();
        if (existingSheets.length > 0 && JSON.stringify(existingSheets) !== JSON.stringify(newSheets)) {
          setIsSubmitting(false);
          setError(`Connector ID '${trimmedId}' already exists with different Google Sheet ID(s). To connect a different Google Sheet, please use a new unique Connector ID.`);
          return;
        }
      }

      await api.saveGoogleSheetsConnector({
        id: trimmedId,
        provider: 'google_sheets',
        email: finalEmail,
        sheet_ids: parsedSheetIds,
        tab_filter: parsedTabFilters,
      });

      setIsSubmitting(false);
      onSuccess();
      onClose();
    } catch (err: any) {
      setIsSubmitting(false);
      setError(err.message || 'Failed to save Google Sheets connector configuration.');
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-900/60 backdrop-blur-xs">
      <div className="relative w-full max-w-xl bg-white dark:bg-zinc-900 rounded-2xl shadow-xl border border-slate-200 dark:border-zinc-800 overflow-hidden flex flex-col max-h-[90vh]">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-slate-200 dark:border-zinc-800 bg-slate-50/50 dark:bg-zinc-900/50">
          <div className="flex items-center gap-3">
            <div className="w-9 h-9 rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 flex items-center justify-center font-bold">
              <FileText className="w-5 h-5" />
            </div>
            <div>
              <h3 className="text-base font-semibold text-slate-900 dark:text-zinc-100">
                Configure Google Sheets Connector
              </h3>
              <p className="text-xs text-slate-500 dark:text-zinc-400">
                Streamlined OAuth-first configuration for Google Sheets sync
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1 rounded-lg text-slate-400 hover:text-slate-600 dark:hover:text-zinc-300 transition-colors"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Form Body */}
        <form onSubmit={handleSubmit} className="p-6 overflow-y-auto space-y-5">
          {error && (
            <div className="p-3.5 rounded-xl bg-rose-50 dark:bg-rose-950/40 border border-rose-200 dark:border-rose-800/40 text-xs text-rose-700 dark:text-rose-300 flex items-start gap-2.5">
              <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" />
              <span>{error}</span>
            </div>
          )}

          {/* 1. Account Selector */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-zinc-300 mb-1.5">
              Google Account
            </label>
            <div className="flex items-center gap-2">
              <div className="relative flex-1 flex items-center gap-1.5">
                <div className="relative flex-1">
                  <select
                    value={selectedEmail}
                    onChange={(e) => setSelectedEmail(e.target.value)}
                    className="w-full px-3.5 py-2 text-sm rounded-xl border border-slate-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-slate-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/20 focus:border-emerald-500 appearance-none pr-8 cursor-pointer"
                  >
                    <option value="">Select or connect an account</option>

                    {accounts.map((acc) => (
                      <option key={acc.email} value={acc.email}>
                        {acc.email} {acc.is_default ? '(Default)' : ''}
                      </option>
                    ))}

                    {selectedEmail && !accounts.some((a) => a.email.toLowerCase() === selectedEmail.toLowerCase()) ? (
                      <option value={selectedEmail}>{selectedEmail}</option>
                    ) : null}
                  </select>
                  <User className="w-4 h-4 text-slate-400 absolute right-3 top-1/2 -translate-y-1/2 pointer-events-none" />
                </div>

                {selectedEmail && (
                  <button
                    type="button"
                    onClick={() => {
                      const updated = accounts.filter((a) => a.email.toLowerCase() !== selectedEmail.toLowerCase());
                      setAccounts(updated);
                      try {
                        localStorage.setItem(STORAGE_KEY, JSON.stringify(updated));
                      } catch (e) {}
                      setSelectedEmail(updated.length > 0 ? updated[0].email : '');
                    }}
                    title="Remove selected account from list"
                    className="p-2 text-slate-400 hover:text-rose-600 dark:hover:text-rose-400 rounded-xl hover:bg-rose-50 dark:hover:bg-rose-950/40 transition-colors shrink-0"
                  >
                    <Trash2 className="w-4 h-4" />
                  </button>
                )}
              </div>

              <button
                type="button"
                onClick={handleAddNewAccount}
                disabled={isAuthorizing}
                className="px-3.5 py-2 text-xs font-semibold rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white shadow-xs transition-colors flex items-center gap-1.5 shrink-0 disabled:opacity-50"
              >
                {isAuthorizing ? (
                  <>
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                    <span>Connecting...</span>
                  </>
                ) : (
                  <>
                    <Plus className="w-3.5 h-3.5" />
                    <span>+ Add New Account</span>
                  </>
                )}
              </button>
            </div>
            <p className="mt-1 text-[11px] text-slate-500 dark:text-zinc-400">
              Select an authorized account or connect a new Google account via OAuth.
            </p>
          </div>

          {/* 2. Connector ID */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-zinc-300 mb-1.5">
              Connector ID
            </label>
            <input
              type="text"
              required
              value={id}
              onChange={(e) => setId(e.target.value)}
              placeholder="e.g. quarterly-sales-report"
              className="w-full px-3.5 py-2 text-sm rounded-xl border border-slate-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-slate-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/20 focus:border-emerald-500 font-mono text-xs"
            />
            <p className="mt-1 text-[11px] text-slate-500 dark:text-zinc-400">
              Unique connector identifier (alphanumeric, hyphens, underscores).
            </p>
          </div>

          {/* 3. Google Sheet IDs */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-zinc-300 mb-1.5">
              Google Sheet IDs or URLs
            </label>
            <textarea
              rows={3}
              required
              value={sheetIdsInput}
              onChange={(e) => setSheetIdsInput(e.target.value)}
              placeholder="1BxiMVs0XRA5nFMdKvBdBZj..., 1cXyZ..."
              className="w-full px-3.5 py-2 text-sm rounded-xl border border-slate-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-slate-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/20 focus:border-emerald-500 font-mono text-xs"
            />
            <p className="mt-1 text-[11px] text-slate-500 dark:text-zinc-400">
              Enter comma-separated Sheet IDs or full Google Sheets URLs (e.g., <code>docs.google.com/spreadsheets/d/<b>SHEET_ID</b>/...</code>).
            </p>
          </div>

          {/* Optional Tab Filter */}
          <div>
            <label className="block text-xs font-medium text-slate-700 dark:text-zinc-300 mb-1.5">
              Tab Filter (Optional)
            </label>
            <input
              type="text"
              value={tabFilterInput}
              onChange={(e) => setTabFilterInput(e.target.value)}
              placeholder="e.g. requirement, story"
              className="w-full px-3.5 py-2 text-sm rounded-xl border border-slate-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-slate-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/20 focus:border-emerald-500 font-mono text-xs"
            />
            <p className="mt-1 text-[11px] text-slate-500 dark:text-zinc-400">
              Comma-separated tab name substrings to include during sync.
            </p>
          </div>

          {/* Footer Buttons */}
          <div className="flex items-center justify-end gap-3 pt-4 border-t border-slate-200 dark:border-zinc-800">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 text-xs font-medium text-slate-700 dark:text-zinc-300 hover:bg-slate-100 dark:hover:bg-zinc-800 rounded-xl transition-colors"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={isSubmitting}
              className="px-4 py-2 text-xs font-medium text-white bg-emerald-600 hover:bg-emerald-500 rounded-xl shadow-xs transition-colors flex items-center gap-2 disabled:opacity-50"
            >
              {isSubmitting ? (
                <>
                  <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                  <span>Saving...</span>
                </>
              ) : (
                <span>Save Connector</span>
              )}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
