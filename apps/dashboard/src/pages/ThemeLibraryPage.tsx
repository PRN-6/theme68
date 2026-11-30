import { useState } from "react";
import { Check, Copy, Download, Eye, Pencil, Plus, RotateCcw, Trash2, Upload } from "lucide-react";
import type { ThemeSummary } from "../types/theme68";

interface ThemeLibraryPageProps {
  themes: ThemeSummary[];
  activeThemeId: string | null;
  previewingThemeId: string | null;
  busy: boolean;
  onApply: (themeId: string) => void;
  onPreview: (themeId: string) => void;
  onRevertPreview: () => void;
  onEdit: (themeId: string, name: string, author: string, desc: string) => void;
  onImport: (archivePath: string) => void;
  onExport: (themeId: string, destinationPath: string) => void;
  onCreate: (id: string, name: string, author: string, desc: string) => void;
  onDuplicate: (sourceId: string, newId: string, newName: string) => void;
  onDelete: (themeId: string) => void;
}

export function ThemeLibraryPage({
  themes,
  activeThemeId,
  previewingThemeId,
  busy,
  onApply,
  onPreview,
  onRevertPreview,
  onEdit,
  onImport,
  onExport,
  onCreate,
  onDuplicate,
  onDelete,
}: ThemeLibraryPageProps) {
  const [importPath, setImportPath] = useState("");
  const [newId, setNewId] = useState("");
  const [newName, setNewName] = useState("");
  const [newAuthor, setNewAuthor] = useState("local");
  const [newDesc, setNewDesc] = useState("");
  const [exportTarget, setExportTarget] = useState("");
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editName, setEditName] = useState("");
  const [editAuthor, setEditAuthor] = useState("");
  const [editDesc, setEditDesc] = useState("");

  const previewingTheme = previewingThemeId
    ? themes.find((t) => t.id === previewingThemeId)
    : null;

  return (
    <div className="space-y-5">
      <div>
        <h2 className="text-xl font-semibold tracking-tight">Theme Library</h2>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Portable `.theme68` declarative packs with SHA-256 verified assets and atomic rollback.
        </p>
      </div>

      {previewingThemeId && (
        <div
          role="status"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-sky-400/50 bg-sky-500/10 px-4 py-3 text-sm"
        >
          <div>
            <strong>Previewing:</strong>{" "}
            <span>{previewingTheme?.name ?? previewingThemeId}</span>{" "}
            <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
              — unsaved temporary preview; revert cleanly or apply permanently.
            </span>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={() => onApply(previewingThemeId)}
              className="rounded-lg bg-sky-500 px-3 py-1 text-xs font-medium text-slate-950 hover:bg-sky-400 disabled:opacity-50"
            >
              Apply Previewed Theme
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={onRevertPreview}
              className="inline-flex items-center gap-1 rounded-lg border border-amber-400/50 px-3 py-1 text-xs font-medium text-amber-300 hover:bg-amber-500/10 disabled:opacity-50"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Revert Preview
            </button>
          </div>
        </div>
      )}

      {/* Create & Import Controls */}
      <div className="grid gap-4 lg:grid-cols-2">
        <section
          className="rounded-xl border p-4"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <h3 className="text-sm font-semibold">Import .theme68 Pack</h3>
          <div className="mt-3 flex gap-2">
            <input
              type="text"
              value={importPath}
              onChange={(e) => setImportPath(e.target.value)}
              placeholder="C:\Users\...\my-theme.theme68"
              aria-label="Theme archive path"
              className="flex-1 rounded-lg border bg-transparent px-3 py-1.5 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <button
              type="button"
              disabled={busy || !importPath.trim()}
              onClick={() => {
                onImport(importPath.trim());
                setImportPath("");
              }}
              className="inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3 py-1.5 text-sm font-medium text-slate-950 hover:bg-sky-400 disabled:opacity-50"
            >
              <Upload className="h-4 w-4" />
              Import
            </button>
          </div>
          <div className="mt-3">
            <label className="block text-xs" style={{ color: "var(--text-secondary)" }}>
              Export folder / destination `.theme68` path
            </label>
            <input
              type="text"
              value={exportTarget}
              onChange={(e) => setExportTarget(e.target.value)}
              placeholder="C:\Users\...\exported.theme68"
              className="mt-1 w-full rounded-lg border bg-transparent px-3 py-1.5 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </div>
        </section>

        <section
          className="rounded-xl border p-4"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <h3 className="text-sm font-semibold">Create Theme From Active Config</h3>
          <div className="mt-3 grid gap-2 sm:grid-cols-2">
            <input
              type="text"
              value={newId}
              onChange={(e) => setNewId(e.target.value)}
              placeholder="theme-id (lowercase slug)"
              className="rounded-lg border bg-transparent px-3 py-1.5 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <input
              type="text"
              value={newName}
              onChange={(e) => setNewName(e.target.value)}
              placeholder="Display Name"
              className="rounded-lg border bg-transparent px-3 py-1.5 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <input
              type="text"
              value={newAuthor}
              onChange={(e) => setNewAuthor(e.target.value)}
              placeholder="Author"
              className="rounded-lg border bg-transparent px-3 py-1.5 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
              style={{ borderColor: "var(--border-subtle)" }}
            />
            <input
              type="text"
              value={newDesc}
              onChange={(e) => setNewDesc(e.target.value)}
              placeholder="Short description"
              className="rounded-lg border bg-transparent px-3 py-1.5 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
              style={{ borderColor: "var(--border-subtle)" }}
            />
          </div>
          <button
            type="button"
            disabled={busy || !newId.trim() || !newName.trim()}
            onClick={() => {
              onCreate(
                newId.trim(),
                newName.trim(),
                newAuthor.trim() || "local",
                newDesc.trim()
              );
              setNewId("");
              setNewName("");
              setNewDesc("");
            }}
            className="mt-3 inline-flex items-center gap-1.5 rounded-lg bg-sky-500 px-3 py-1.5 text-sm font-medium text-slate-950 hover:bg-sky-400 disabled:opacity-50"
          >
            <Plus className="h-4 w-4" />
            Save Current Setup as Theme
          </button>
        </section>
      </div>

      {/* Installed Themes List */}
      {themes.length === 0 ? (
        <div
          className="rounded-xl border p-6 text-center text-sm"
          style={{
            backgroundColor: "var(--bg-card)",
            borderColor: "var(--border-subtle)",
            color: "var(--text-secondary)",
          }}
        >
          No theme packs installed yet. Import a `.theme68` pack or save your current setup above.
        </div>
      ) : (
        <div className="grid gap-3 md:grid-cols-2">
          {themes.map((t) => {
            const isActive = activeThemeId === t.id || t.is_active;
            return (
              <div
                key={t.id}
                className={`rounded-xl border p-4 ${
                  isActive ? "border-sky-400" : ""
                }`}
                style={{
                  backgroundColor: "var(--bg-card)",
                  borderColor: isActive ? undefined : "var(--border-subtle)",
                }}
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <h4 className="text-base font-semibold">{t.name}</h4>
                      <span
                        className="rounded px-1.5 py-0.5 text-[11px]"
                        style={{
                          backgroundColor: "rgba(148, 163, 184, 0.14)",
                        }}
                      >
                        v{t.version}
                      </span>
                      {isActive && (
                        <span className="inline-flex items-center gap-1 rounded bg-emerald-500/15 px-1.5 py-0.5 text-[11px] font-medium text-emerald-400">
                          <Check className="h-3 w-3" /> Active
                        </span>
                      )}
                    </div>
                    <p className="mt-1 text-xs" style={{ color: "var(--text-secondary)" }}>
                      by {t.author} • Profile: {t.performance_profile}
                    </p>
                  </div>
                </div>

                <p className="mt-2 text-sm" style={{ color: "var(--text-secondary)" }}>
                  {t.description}
                </p>

                <div className="mt-3 flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => onApply(t.id)}
                    className="rounded-lg bg-sky-500 px-3 py-1 text-xs font-medium text-slate-950 hover:bg-sky-400 disabled:opacity-50"
                  >
                    Apply
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => onPreview(t.id)}
                    className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium hover:bg-sky-500/10 disabled:opacity-50"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <Eye className="h-3.5 w-3.5" />
                    Preview
                  </button>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() =>
                      onDuplicate(t.id, `${t.id}-copy`, `${t.name} Copy`)
                    }
                    className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium hover:bg-sky-500/10 disabled:opacity-50"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <Copy className="h-3.5 w-3.5" />
                    Duplicate
                  </button>
                  <button
                    type="button"
                    disabled={busy || !exportTarget.trim()}
                    onClick={() => onExport(t.id, exportTarget.trim())}
                    className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium hover:bg-sky-500/10 disabled:opacity-50"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <Download className="h-3.5 w-3.5" />
                    Export
                  </button>
                  {!t.built_in && (
                    <>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => {
                          setEditingId(t.id);
                          setEditName(t.name);
                          setEditAuthor(t.author);
                          setEditDesc(t.description);
                        }}
                        className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium hover:bg-sky-500/10 disabled:opacity-50"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <Pencil className="h-3.5 w-3.5" />
                        Edit
                      </button>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => onDelete(t.id)}
                        className="inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium text-rose-400 hover:bg-rose-500/10 disabled:opacity-50"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                        Delete
                      </button>
                    </>
                  )}
                </div>

                {editingId === t.id && (
                  <div
                    className="mt-3 space-y-2 rounded-lg border p-3 text-xs"
                    style={{ borderColor: "var(--border-subtle)" }}
                  >
                    <input
                      type="text"
                      aria-label="Edit theme name"
                      value={editName}
                      onChange={(e) => setEditName(e.target.value)}
                      placeholder="Theme Name"
                      className="w-full rounded border bg-transparent px-2 py-1 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
                      style={{ borderColor: "var(--border-subtle)" }}
                    />
                    <input
                      type="text"
                      aria-label="Edit theme author"
                      value={editAuthor}
                      onChange={(e) => setEditAuthor(e.target.value)}
                      placeholder="Author"
                      className="w-full rounded border bg-transparent px-2 py-1 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
                      style={{ borderColor: "var(--border-subtle)" }}
                    />
                    <input
                      type="text"
                      aria-label="Edit theme description"
                      value={editDesc}
                      onChange={(e) => setEditDesc(e.target.value)}
                      placeholder="Description"
                      className="w-full rounded border bg-transparent px-2 py-1 text-sm focus:outline-none focus:ring-2 focus:ring-sky-400"
                      style={{ borderColor: "var(--border-subtle)" }}
                    />
                    <div className="flex gap-2">
                      <button
                        type="button"
                        disabled={busy || !editName.trim() || !editAuthor.trim()}
                        onClick={() => {
                          onEdit(t.id, editName.trim(), editAuthor.trim(), editDesc.trim());
                          setEditingId(null);
                        }}
                        className="rounded bg-sky-500 px-2.5 py-1 font-medium text-slate-950 hover:bg-sky-400 disabled:opacity-50"
                      >
                        Save Theme Metadata
                      </button>
                      <button
                        type="button"
                        onClick={() => setEditingId(null)}
                        className="rounded border px-2.5 py-1"
                        style={{ borderColor: "var(--border-subtle)" }}
                      >
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
