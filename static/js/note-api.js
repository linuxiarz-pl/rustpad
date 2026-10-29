/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

import { api } from "@rustpad/api";
import { askConfirm } from "@rustpad/modal";
import { NoteSocket, PadSocket } from "@rustpad/socket";
import { queueToast } from "@rustpad/toast";

function encode(value) {
  return encodeURIComponent(value);
}

export function createPadAdapter() {
  const slug = location.pathname.split("/").filter(Boolean)[1];
  const base = `/api/pads/${encode(slug)}`;

  return {
    access: { kind: "pad", key: slug },
    favorite: { kind: "pad", slug },
    passwordScope: "note",
    addressSelector: "#document-url",
    title: info => `${info.title} · RustPad`,
    loadInfo: headers => api(base, { headers }),
    renameTitle: (headers, name) => api(`${base}/rename`, {
      method: "POST", headers, body: JSON.stringify({ name }),
    }),
    loadColor: headers => api(`${base}/editor-color`, { headers }),
    saveColor: (headers, color) => api(`${base}/editor-color`, { method: "POST", headers, body: JSON.stringify({ color }) }),
    saveEditorSettings: (headers, settings) => api(`${base}/editor-settings`, { method: "POST", headers, body: JSON.stringify(settings) }),
    fileEndpoints: {
      list: `${base}/files`,
      upload: `${base}/files`,
      remove: fileId => `${base}/files/${encode(fileId)}`,
    },
    createSocket: options => new PadSocket({ slug, ...options }),
    requestAccess: password => api("/api/access-token", {
      method: "POST",
      body: JSON.stringify({ kind: "pad", slug, password }),
    }),
    setPassword: (password, clientId) => api(`${base}/password`, {
      method: "POST",
      body: JSON.stringify({ password, client_id: clientId || null }),
    }),
    publish: (accessToken, allowTaskUpdates, unprotectPage, enabled = true) => api(`${base}/publish`, {
      method: "POST",
      body: JSON.stringify({ access_token: accessToken || null, allow_task_updates: allowTaskUpdates, unprotect_page: unprotectPage, enabled }),
    }),
    loadHistory: accessToken => api(`${base}/history`, {
      method: "POST",
      body: JSON.stringify({ access_token: accessToken || null }),
    }),
    restoreRevision: (revisionId, accessToken) => api(`${base}/restore`, {
      method: "POST",
      body: JSON.stringify({ access_token: accessToken || null, revision_id: revisionId }),
    }),
    configureView() { },
    deleteNote: null,
  };
}

export function createWorkspaceNoteAdapter() {
  const parts = location.pathname.split("/").filter(Boolean);
  const workspaceSlug = parts[1];
  const noteSlug = parts[3];
  const base = `/api/workspaces/${encode(workspaceSlug)}/notes/${encode(noteSlug)}`;

  return {
    access: { kind: "workspace", key: workspaceSlug },
    favorite: { kind: "note", slug: noteSlug, workspace_slug: workspaceSlug },
    passwordScope: "workspace",
    addressSelector: "#document-url",
    title: info => `${info.title} · ${info.workspace_title}`,
    loadInfo: headers => api(base, { headers }),
    renameTitle: (headers, name) => api(`${base}/rename`, {
      method: "POST", headers, body: JSON.stringify({ name }),
    }),
    loadColor: headers => api(`${base}/editor-color`, { headers }),
    saveColor: (headers, color) => api(`${base}/editor-color`, { method: "POST", headers, body: JSON.stringify({ color }) }),
    saveEditorSettings: (headers, settings) => api(`${base}/editor-settings`, { method: "POST", headers, body: JSON.stringify(settings) }),
    fileEndpoints: {
      list: `${base}/files`,
      upload: `${base}/files`,
      remove: fileId => `${base}/files/${encode(fileId)}`,
    },
    createSocket: options => new NoteSocket({ workspaceSlug, noteSlug, ...options }),
    requestAccess: password => api("/api/access-token", {
      method: "POST",
      body: JSON.stringify({ kind: "workspace", slug: workspaceSlug, password }),
    }),
    setPassword: (password, clientId) => api(`/api/workspaces/${encode(workspaceSlug)}/password`, {
      method: "POST",
      body: JSON.stringify({ password, client_id: clientId || null }),
    }),
    publish: (accessToken, allowTaskUpdates, unprotectPage, enabled = true) => api(`${base}/publish`, {
      method: "POST",
      body: JSON.stringify({ access_token: accessToken || null, allow_task_updates: allowTaskUpdates, unprotect_page: unprotectPage, enabled }),
    }),
    loadHistory: accessToken => api(`${base}/history`, {
      method: "POST",
      body: JSON.stringify({ access_token: accessToken || null }),
    }),
    restoreRevision: (revisionId, accessToken) => api(`${base}/restore`, {
      method: "POST",
      body: JSON.stringify({ access_token: accessToken || null, revision_id: revisionId }),
    }),
    configureView(info) {
      const button = document.querySelector("#delete-note");
      if (!button) return;
      button.hidden = !info.can_delete;
      button.title = info.note_protected
        ? "Delete protected note (owner only)"
        : "Delete note";
    },
    async deleteNote(info, accessToken) {
      const archive = Boolean(info.archive_deleted_notes);
      const message = archive
        ? `Delete note “${info.title}”? It will be archived and hidden from this workspace, but kept in the database.`
        : `Delete note “${info.title}”? This cannot be undone.`;
      if (!await askConfirm(message, {
        title: "Delete note",
        confirmText: archive ? "Archive" : "Delete",
        danger: true,
      })) return;
      const result = await api(base, {
        method: "DELETE",
        body: JSON.stringify({ access_token: accessToken || null }),
      });
      queueToast(result.archived ? `The note "${info.title}" was archived.` : `The note "${info.title}" was deleted.`, {
        type: "success",
        title: result.archived ? "Note archived" : "Note deleted",
      });
      location.assign(`/w/${encode(workspaceSlug)}`);
    },
  };
}
