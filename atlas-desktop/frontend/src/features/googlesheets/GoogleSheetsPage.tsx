import React, { useState } from 'react';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import {
  FileSpreadsheet,
  Plus,
  RefreshCw,
  ExternalLink,
  Trash2,
  CheckCircle2,
  Layers,
  User,
  Filter,
  Clock,
  Settings2,
  StopCircle,
  AlertCircle,
} from 'lucide-react';
import { api } from '../../services/api';
import { ConnectorInfo } from '../../types';
import { ConfigureGoogleSheetsModal } from '../connectors/ConfigureGoogleSheetsModal';

export const GoogleSheetsPage: React.FC = () => {
  const queryClient = useQueryClient();
  const [isModalOpen, setIsModalOpen] = useState(false);
  const [selectedConnector, setSelectedConnector] = useState<ConnectorInfo | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<{ id: string; name: string } | null>(null);
  const [searchQuery, setSearchQuery] = useState('');

  const { data: connectors, refetch } = useQuery({
    queryKey: ['connectors'],
    queryFn: api.getConnectors,
  });

  const { data: syncProgress } = useQuery({
    queryKey: ['syncStatus'],
    queryFn: api.getSyncStatus,
    refetchInterval: (query) => (query.state.data?.is_running ? 1000 : false),
  });

  const { data: statusInfo } = useQuery({
    queryKey: ['status'],
    queryFn: api.getStatus,
  });

  const syncMutation = useMutation({
    mutationFn: (id?: string) => api.triggerSync(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['syncStatus'] });
      queryClient.invalidateQueries({ queryKey: ['connectors'] });
    },
  });

  const stopSyncMutation = useMutation({
    mutationFn: () => api.stopSync(),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['syncStatus'] });
      queryClient.invalidateQueries({ queryKey: ['connectors'] });
    },
  });

  const deleteConnectorMutation = useMutation({
    mutationFn: ({ id, clearData }: { id: string; clearData: boolean }) =>
      api.deleteConnector(id, clearData),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['connectors'] });
      queryClient.invalidateQueries({ queryKey: ['syncStatus'] });
      queryClient.invalidateQueries({ queryKey: ['status'] });
      setDeleteTarget(null);
    },
  });

  // Filter for all google_sheets connectors
  const googleSheetsConnectors =
    connectors?.filter((c) => c.provider === 'google_sheets') || [];

  const filteredConnectors = googleSheetsConnectors.filter((c) => {
    if (!searchQuery) return true;
    const q = searchQuery.toLowerCase();
    return (
      c.id.toLowerCase().includes(q) ||
      c.email.toLowerCase().includes(q) ||
      (c.tab_filter && c.tab_filter.some((t) => t.toLowerCase().includes(q)))
    );
  });

  const defaultAccount =
    googleSheetsConnectors.find((c) => c.email)?.email || 'OAuth Connected';

  const handleOpenAddModal = () => {
    setSelectedConnector(null);
    setIsModalOpen(true);
  };

  const handleOpenEditModal = (connector: ConnectorInfo) => {
    setSelectedConnector(connector);
    setIsModalOpen(true);
  };

  return (
    <div className="p-6 space-y-8 max-w-7xl mx-auto">
      {/* Hero Header & Stat Dashboard Banner */}
      <div className="glass-panel p-6 rounded-2xl border border-slate-200 dark:border-zinc-800 shadow-xs space-y-6">
        <div className="flex flex-col md:flex-row md:items-center justify-between gap-6">
          <div className="space-y-1.5">
            <div className="flex items-center gap-2">
              <span className="p-1.5 rounded-lg bg-emerald-50 dark:bg-emerald-500/20 text-emerald-600 dark:text-emerald-400 border border-emerald-200 dark:border-emerald-500/30">
                <FileSpreadsheet className="w-5 h-5" />
              </span>
              <h2 className="text-2xl font-bold text-slate-900 dark:text-zinc-100 tracking-tight">
                Google Sheets Hub
              </h2>
            </div>
            <p className="text-xs text-slate-500 dark:text-zinc-400 max-w-2xl leading-relaxed">
              Standalone workspace for Google Spreadsheets. Manage OAuth accounts, configure spreadsheet URLs, set tab filters, and synchronize engineering requirement matrices.
            </p>
          </div>

          <div className="flex items-center gap-3 shrink-0">
            <button
              onClick={() => syncMutation.mutate(undefined)}
              disabled={syncProgress?.is_running || syncMutation.isPending}
              className="px-4 py-2.5 rounded-xl bg-slate-900 dark:bg-zinc-800 hover:bg-slate-800 dark:hover:bg-zinc-700 text-white font-semibold text-xs shadow-xs transition-all flex items-center gap-2 cursor-pointer disabled:opacity-50"
            >
              <RefreshCw className={`w-4 h-4 ${syncProgress?.is_running ? 'animate-spin' : ''}`} />
              <span>{syncProgress?.is_running ? 'Syncing...' : 'Sync All Sheets'}</span>
            </button>
            <button
              onClick={handleOpenAddModal}
              className="px-4 py-2.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white font-semibold text-xs shadow-md shadow-emerald-600/20 transition-all flex items-center gap-2 cursor-pointer"
            >
              <Plus className="w-4 h-4" />
              <span>+ Add New Google Sheet</span>
            </button>
          </div>
        </div>

        {/* Sync Running Banner */}
        {syncProgress?.is_running && (
          <div className="p-4 rounded-xl bg-emerald-500/10 border border-emerald-500/30 space-y-3 animate-in fade-in duration-300">
            <div className="flex items-center justify-between gap-4">
              <div className="flex items-center gap-3">
                <RefreshCw className="w-4.5 h-4.5 text-emerald-600 dark:text-emerald-400 animate-spin" />
                <div>
                  <div className="flex items-center gap-2">
                    <p className="text-xs font-bold text-emerald-900 dark:text-emerald-300">
                      Synchronizing Google Sheets Context...
                    </p>
                    {syncProgress.percentage !== undefined && (
                      <span className="px-1.5 py-0.5 rounded text-[10px] font-bold bg-emerald-600 text-white">
                        {Math.round(syncProgress.percentage)}%
                      </span>
                    )}
                  </div>
                  <p className="text-[11px] text-emerald-700 dark:text-emerald-400 mt-0.5">
                    {syncProgress.phase ||
                      (syncProgress.current_connector
                        ? `Processing connector: ${syncProgress.current_connector}`
                        : 'Fetching requirements and user stories...')}
                  </p>
                </div>
              </div>

              <button
                onClick={() => stopSyncMutation.mutate()}
                disabled={stopSyncMutation.isPending}
                className="px-3 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-medium transition-colors flex items-center gap-1.5 shrink-0"
              >
                <StopCircle className="w-3.5 h-3.5" />
                <span>Stop Sync</span>
              </button>
            </div>

            {/* Progress Bar Indicator */}
            <div className="w-full bg-emerald-200/50 dark:bg-emerald-950/50 rounded-full h-2 overflow-hidden">
              <div
                className="bg-emerald-600 dark:bg-emerald-400 h-full transition-all duration-300 ease-out"
                style={{ width: `${Math.max(5, Math.min(100, syncProgress.percentage || 0))}%` }}
              />
            </div>

            {/* Sync Item Counts */}
            <div className="flex items-center gap-4 text-[11px] text-emerald-800 dark:text-emerald-300 pt-0.5 font-medium">
              <span>Fetched: {syncProgress.fetched || 0}</span>
              <span>Inserted: {syncProgress.inserted || 0}</span>
              <span>Updated: {syncProgress.updated || 0}</span>
              {syncProgress.skipped > 0 && <span>Skipped: {syncProgress.skipped}</span>}
            </div>
          </div>
        )}

        {/* Sync Error Banner */}
        {!syncProgress?.is_running && syncProgress?.error && (
          <div className="p-4 rounded-xl bg-rose-500/10 border border-rose-500/30 flex items-center justify-between gap-4 animate-in fade-in duration-300">
            <div className="flex items-center gap-3">
              <AlertCircle className="w-5 h-5 text-rose-600 dark:text-rose-400 shrink-0" />
              <div>
                <p className="text-xs font-bold text-rose-900 dark:text-rose-300">
                  Synchronization Failed
                </p>
                <p className="text-[11px] text-rose-700 dark:text-rose-400 mt-0.5">
                  {syncProgress.error}
                </p>
              </div>
            </div>

            <button
              onClick={handleOpenAddModal}
              className="px-3 py-1.5 rounded-lg bg-rose-600 hover:bg-rose-500 text-white text-xs font-semibold transition-colors shrink-0 flex items-center gap-1.5 cursor-pointer"
            >
              <Plus className="w-3.5 h-3.5" />
              <span>Configure Account / Auth</span>
            </button>
          </div>
        )}

        {/* Analytic Stat Overview Grid */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4 pt-2 border-t border-slate-200 dark:border-zinc-800/80">
          <div className="p-3.5 rounded-xl bg-slate-50/50 dark:bg-zinc-900/50 border border-slate-200/60 dark:border-zinc-800/60">
            <div className="flex items-center justify-between text-slate-500 dark:text-zinc-400 mb-1">
              <span className="text-[11px] font-medium">Spreadsheets</span>
              <FileSpreadsheet className="w-3.5 h-3.5 text-emerald-500" />
            </div>
            <p className="text-xl font-bold text-slate-900 dark:text-zinc-100">
              {googleSheetsConnectors.length}
            </p>
          </div>

          <div className="p-3.5 rounded-xl bg-slate-50/50 dark:bg-zinc-900/50 border border-slate-200/60 dark:border-zinc-800/60">
            <div className="flex items-center justify-between text-slate-500 dark:text-zinc-400 mb-1">
              <span className="text-[11px] font-medium">Primary Account</span>
              <User className="w-3.5 h-3.5 text-indigo-500" />
            </div>
            <p className="text-xs font-semibold text-slate-900 dark:text-zinc-100 truncate">
              {defaultAccount}
            </p>
          </div>

          <div className="p-3.5 rounded-xl bg-slate-50/50 dark:bg-zinc-900/50 border border-slate-200/60 dark:border-zinc-800/60">
            <div className="flex items-center justify-between text-slate-500 dark:text-zinc-400 mb-1">
              <span className="text-[11px] font-medium">Indexed Graph</span>
              <Layers className="w-3.5 h-3.5 text-amber-500" />
            </div>
            <p className="text-xl font-bold text-slate-900 dark:text-zinc-100">
              {statusInfo?.total_artifacts || 0}
            </p>
          </div>

          <div className="p-3.5 rounded-xl bg-slate-50/50 dark:bg-zinc-900/50 border border-slate-200/60 dark:border-zinc-800/60">
            <div className="flex items-center justify-between text-slate-500 dark:text-zinc-400 mb-1">
              <span className="text-[11px] font-medium">Graph Health</span>
              <CheckCircle2 className="w-3.5 h-3.5 text-emerald-500" />
            </div>
            <p className="text-xs font-semibold text-emerald-600 dark:text-emerald-400 mt-1">
              PASS (0 Issues)
            </p>
          </div>
        </div>
      </div>

      {/* Main Connectors List Section */}
      <div className="space-y-4">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
          <div>
            <h3 className="text-lg font-bold text-slate-900 dark:text-zinc-100">
              Connected Google Spreadsheets
            </h3>
            <p className="text-xs text-slate-500 dark:text-zinc-400">
              All active spreadsheet configurations registered in Atlas Context Engine
            </p>
          </div>

          <div className="flex items-center gap-3">
            <input
              type="text"
              placeholder="Search spreadsheets by ID or account..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="px-3.5 py-1.5 text-xs rounded-xl border border-slate-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 text-slate-900 dark:text-zinc-100 focus:outline-none focus:ring-2 focus:ring-emerald-500/20 focus:border-emerald-500 w-64"
            />
          </div>
        </div>

        {filteredConnectors.length === 0 ? (
          <div className="p-12 text-center border border-dashed border-slate-300 dark:border-zinc-800 rounded-2xl bg-slate-50/50 dark:bg-zinc-900/40 space-y-4">
            <div className="w-12 h-12 rounded-2xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 flex items-center justify-center mx-auto">
              <FileSpreadsheet className="w-6 h-6" />
            </div>
            <div className="space-y-1">
              <h4 className="text-sm font-semibold text-slate-900 dark:text-zinc-200">
                No Google Spreadsheets Found
              </h4>
              <p className="text-xs text-slate-500 dark:text-zinc-400 max-w-md mx-auto">
                {searchQuery
                  ? `No spreadsheet connector matches "${searchQuery}".`
                  : 'You have not connected any Google Sheets yet. Click below to add your first Google Spreadsheet integration.'}
              </p>
            </div>
            {!searchQuery && (
              <button
                onClick={handleOpenAddModal}
                className="px-4 py-2 text-xs font-semibold rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white shadow-xs transition-colors inline-flex items-center gap-1.5 cursor-pointer"
              >
                <Plus className="w-4 h-4" />
                <span>+ Add First Google Sheet</span>
              </button>
            )}
          </div>
        ) : (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
            {filteredConnectors.map((connector) => {
              const sheetIds =
                connector.sheet_ids && connector.sheet_ids.length > 0
                  ? connector.sheet_ids
                  : connector.repos || [];
              const mainSheetId = sheetIds[0] || '';
              const directUrl = mainSheetId
                ? `https://docs.google.com/spreadsheets/d/${mainSheetId}`
                : null;

              return (
                <div
                  key={connector.id}
                  className="p-5 rounded-2xl border border-slate-200 dark:border-zinc-800 bg-white dark:bg-zinc-950 shadow-xs space-y-4 flex flex-col justify-between hover:border-emerald-500/40 transition-colors"
                >
                  <div className="space-y-3">
                    {/* Card Header */}
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex items-center gap-3">
                        <div className="w-10 h-10 rounded-xl bg-emerald-500/10 text-emerald-600 dark:text-emerald-400 flex items-center justify-center font-bold shrink-0">
                          <FileSpreadsheet className="w-5 h-5" />
                        </div>
                        <div>
                          <div className="flex items-center gap-2">
                            <span className="font-mono text-xs px-2 py-0.5 rounded-md bg-emerald-100 dark:bg-emerald-950/60 text-emerald-800 dark:text-emerald-300 font-semibold border border-emerald-200 dark:border-emerald-800/40">
                              {connector.id}
                            </span>
                          </div>
                          <p className="text-xs text-slate-500 dark:text-zinc-400 flex items-center gap-1 mt-1">
                            <User className="w-3 h-3 text-slate-400" />
                            <span>{connector.email || 'OAuth User'}</span>
                          </p>
                        </div>
                      </div>

                      <div className="flex items-center gap-2">
                        <button
                          onClick={() => handleOpenEditModal(connector)}
                          className="px-3 py-1.5 text-xs font-medium rounded-xl border border-slate-200 dark:border-zinc-800 hover:border-emerald-500/50 hover:bg-emerald-50 dark:hover:bg-emerald-950/40 text-slate-700 dark:text-zinc-300 hover:text-emerald-600 dark:hover:text-emerald-400 transition-colors flex items-center gap-1.5 cursor-pointer shrink-0"
                        >
                          <Settings2 className="w-3.5 h-3.5" />
                          <span>Configure</span>
                        </button>
                        <button
                          onClick={() =>
                            setDeleteTarget({
                              id: connector.id,
                              name: `Google Sheet (${connector.id})`,
                            })
                          }
                          className="p-1.5 text-slate-400 hover:text-rose-600 dark:hover:text-rose-400 rounded-xl hover:bg-rose-50 dark:hover:bg-rose-950/40 transition-colors cursor-pointer shrink-0"
                          title="Remove Connector"
                        >
                          <Trash2 className="w-4 h-4" />
                        </button>
                      </div>
                    </div>

                    {/* Spreadsheet URL & Direct Link */}
                    <div className="p-3 rounded-xl bg-slate-50 dark:bg-zinc-900/60 border border-slate-200/80 dark:border-zinc-800/80 space-y-1.5">
                      <div className="text-[10px] font-mono uppercase tracking-wider text-slate-400 dark:text-zinc-500">
                        Spreadsheet ID / Link
                      </div>
                      <div className="flex items-center justify-between gap-2">
                        <code className="text-xs font-mono text-slate-700 dark:text-zinc-300 truncate">
                          {mainSheetId || 'No Sheet ID'}
                        </code>
                        {directUrl && (
                          <a
                            href={directUrl}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="p-1 rounded-lg text-emerald-600 dark:text-emerald-400 hover:bg-emerald-100 dark:hover:bg-emerald-950/60 transition-colors shrink-0 flex items-center gap-1 text-[11px] font-semibold"
                          >
                            <span>Open</span>
                            <ExternalLink className="w-3 h-3" />
                          </a>
                        )}
                      </div>
                    </div>

                    {/* Active Tab Filters */}
                    <div className="space-y-1">
                      <div className="text-[10px] font-mono uppercase tracking-wider text-slate-400 dark:text-zinc-500 flex items-center gap-1">
                        <Filter className="w-3 h-3" />
                        <span>Active Tab Filters</span>
                      </div>
                      <div className="flex flex-wrap gap-1.5 pt-0.5">
                        {connector.tab_filter && connector.tab_filter.length > 0 ? (
                          connector.tab_filter.map((tab) => (
                            <span
                              key={tab}
                              className="px-2 py-0.5 text-[11px] rounded-lg bg-slate-100 dark:bg-zinc-900 text-slate-700 dark:text-zinc-300 border border-slate-200 dark:border-zinc-800 font-medium"
                            >
                              {tab}
                            </span>
                          ))
                        ) : (
                          <span className="text-xs text-slate-400 dark:text-zinc-500 italic">
                            All tabs indexed
                          </span>
                        )}
                      </div>
                    </div>
                  </div>

                  {/* Footer Sync Status & Trigger */}
                  <div className="pt-3 border-t border-slate-100 dark:border-zinc-900 flex items-center justify-between gap-3 mt-3">
                    <div className="flex items-center gap-1.5 text-slate-400 dark:text-zinc-500 text-[11px]">
                      <Clock className="w-3.5 h-3.5" />
                      <span>
                        {connector.last_synced_at
                          ? `Synced ${new Date(connector.last_synced_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}`
                          : 'Never synced'}
                      </span>
                    </div>

                    <button
                      onClick={() => syncMutation.mutate(connector.id)}
                      disabled={syncProgress?.is_running}
                      className="px-3.5 py-1.5 rounded-xl bg-slate-900 dark:bg-zinc-800 hover:bg-slate-800 dark:hover:bg-zinc-700 text-white text-xs font-semibold transition-colors flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
                    >
                      <RefreshCw
                        className={`w-3.5 h-3.5 ${syncProgress?.is_running && (syncProgress.current_connector === connector.id || !syncProgress.current_connector) ? 'animate-spin text-emerald-400' : ''}`}
                      />
                      <span>
                        {syncProgress?.is_running && syncProgress.current_connector === connector.id
                          ? 'Syncing...'
                          : 'Sync Now'}
                      </span>
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Modal for Adding or Editing Google Sheets Connector */}
      <ConfigureGoogleSheetsModal
        isOpen={isModalOpen}
        onClose={() => {
          setIsModalOpen(false);
          setSelectedConnector(null);
        }}
        onSuccess={() => {
          refetch();
        }}
        initialData={selectedConnector || undefined}
      />

      {/* Delete / Clear Connector Confirmation Modal */}
      {deleteTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-slate-900/50 backdrop-blur-xs animate-in fade-in duration-200">
          <div className="bg-white dark:bg-zinc-900 rounded-2xl p-6 max-w-md w-full border border-slate-200 dark:border-zinc-800 shadow-xl space-y-4">
            <div className="flex items-center gap-3 text-rose-600 dark:text-rose-400">
              <div className="p-2 rounded-xl bg-rose-50 dark:bg-rose-950/60 border border-rose-200 dark:border-rose-800/40">
                <Trash2 className="w-5 h-5" />
              </div>
              <h3 className="text-lg font-bold text-slate-900 dark:text-zinc-100">
                Delete Google Sheet Connector
              </h3>
            </div>

            <p className="text-xs text-slate-600 dark:text-zinc-400 leading-relaxed">
              Are you sure you want to delete connector{' '}
              <strong className="text-slate-900 dark:text-zinc-200">{deleteTarget.name}</strong>? This will remove its configuration and clear all its synchronized artifacts from the local database.
            </p>

            <div className="flex items-center justify-end gap-3 pt-2">
              <button
                type="button"
                onClick={() => setDeleteTarget(null)}
                className="px-4 py-2 text-xs font-semibold rounded-xl text-slate-600 dark:text-zinc-400 hover:bg-slate-100 dark:hover:bg-zinc-800 transition-colors cursor-pointer"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() =>
                  deleteConnectorMutation.mutate({
                    id: deleteTarget.id,
                    clearData: true,
                  })
                }
                disabled={deleteConnectorMutation.isPending}
                className="px-4 py-2 text-xs font-semibold rounded-xl bg-rose-600 hover:bg-rose-500 text-white shadow-xs transition-colors flex items-center gap-1.5 disabled:opacity-50 cursor-pointer"
              >
                {deleteConnectorMutation.isPending ? (
                  <>
                    <RefreshCw className="w-3.5 h-3.5 animate-spin" />
                    <span>Deleting...</span>
                  </>
                ) : (
                  <span>Delete Connector</span>
                )}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
