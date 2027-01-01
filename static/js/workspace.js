/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

import { installGlobalDiagnostics, logInfo } from "@rustpad/logger";
installGlobalDiagnostics();

import { api } from "@rustpad/api";
import { copyText } from "@rustpad/clipboard";
import { getNickname, getAccessToken, getGuestId, setAccessToken } from "@rustpad/session";
import { bindIdentityDialog, validateCurrentSession } from "@rustpad/auth-ui";
import { askConfirm } from "@rustpad/modal";
import { escapeHtml, isResourceAccessError, safeAppUrl } from "@rustpad/security";
import { consumeQueuedToast, toast } from "@rustpad/toast";
import { formatDateTime, formatNumber, t } from "@rustpad/i18n";

consumeQueuedToast();

const parts = location.pathname.split("/").filter(Boolean);
const slug = parts[1];
let info;
const shareToken = new URLSearchParams(location.search).get("share");
let accessToken = shareToken || getAccessToken("workspace", slug);
let nickname = getNickname();
let accountSession = null;
getGuestId();
const workspaceWatchClientId = `workspace_watch_${crypto.randomUUID()}`;
let workspaceWatchSocket;
let workspaceWatchPingTimer;
let workspaceWatchReconnectTimer;
let workspaceWatchIntentionalClose = false;
let workspaceLockedForPassword = false;
const dialog = document.querySelector("#password-dialog");
const identityDialog = document.querySelector("#identity-dialog");
const workspaceContent = document.querySelector("#workspace-content");
const notesList = document.querySelector("#notes-list");
const notesSearch = document.querySelector("#notes-search");
const notesPerPage = document.querySelector("#notes-per-page");
const notesPagination = document.querySelector("#notes-pagination");
const workspacePasswordForm = document.querySelector("#workspace-password-form");
const workspacePasswordInput = document.querySelector("#workspace-set-password");
const workspacePasswordError = document.querySelector("#workspace-password-error");
const workspaceSettingsForm = document.querySelector("#workspace-settings-form");
const workspaceSettingsButton = document.querySelector("#workspace-settings-button");
const archiveDeletedNotesToggle = document.querySelector("#archive-deleted-notes");
const workspaceSettingsStatus = document.querySelector("#workspace-settings-status");
const archivedNotesButton = document.querySelector("#archived-notes-button");
const archivedNotesDialog = document.querySelector("#archived-notes-dialog");
const archivedNotesList = document.querySelector("#archived-notes-list");
let notesPage = 1;
let notesSearchTimer;
const notesViewKey = `rustpad:workspace:${slug}:notes-view`;
let notesView = localStorage.getItem(notesViewKey) === "table" ? "table" : "grid";
const notesPerPageKey = `rustpad:workspace:${slug}:notes-per-page`;
try {
  const savedPerPage = localStorage.getItem(notesPerPageKey);
  if (savedPerPage && [...notesPerPage.options].some(option => option.value === savedPerPage)) notesPerPage.value = savedPerPage;
} catch { /* storage may be blocked */ }
let notesCache = [];
let archivedNotesCache = [];
let noteTitleOpenTimer = 0;
let selectMode = false;
const selectedNotes = new Set();

document.addEventListener("pointerdown", event => {
  if (!noteTitleOpenTimer) return;
  const target = event.target instanceof Element ? event.target : null;
  if (target?.closest("[data-note-rename]")) return;
  clearTimeout(noteTitleOpenTimer);
  noteTitleOpenTimer = 0;
}, true);

function updateWorkspacePasswordControl() {
  workspacePasswordForm.hidden = Boolean(info?.protected || !info?.can_set_password);
}

function updateWorkspaceSettingsControl() {
  const canManage = Boolean(info?.can_manage_settings);
  workspaceSettingsButton.hidden = !canManage;
  archivedNotesButton.hidden = !canManage;
  if (!canManage) {
    workspaceSettingsForm.hidden = true;
    workspaceSettingsButton.setAttribute("aria-expanded", "false");
  }
  archiveDeletedNotesToggle.checked = Boolean(info?.archive_deleted_notes);
}

function stopWorkspaceWatch() {
  clearInterval(workspaceWatchPingTimer);
  clearTimeout(workspaceWatchReconnectTimer);
  workspaceWatchPingTimer = undefined;
  workspaceWatchReconnectTimer = undefined;
  if (workspaceWatchSocket) {
    workspaceWatchIntentionalClose = true;
    workspaceWatchSocket.close();
    workspaceWatchSocket = undefined;
  }
}

function lockWorkspaceForPassword(message = "A password was set for this workspace. Enter it to continue.") {
  workspaceLockedForPassword = true;
  info = { ...info, protected: true, access_level: "none", can_set_password: false };
  stopWorkspaceWatch();
  workspaceContent.hidden = true;
  document.querySelector("#password-error").textContent = message;
  if (!dialog.open) dialog.showModal();
  document.querySelector("#open-password")?.focus();
}

function scheduleWorkspaceWatchReconnect() {
  clearTimeout(workspaceWatchReconnectTimer);
  if (workspaceLockedForPassword || !nickname) return;
  workspaceWatchReconnectTimer = window.setTimeout(connectWorkspaceWatch, 1500);
}

function connectWorkspaceWatch() {
  if (workspaceLockedForPassword || !nickname) return;
  if (workspaceWatchSocket?.readyState === WebSocket.OPEN || workspaceWatchSocket?.readyState === WebSocket.CONNECTING) return;
  clearTimeout(workspaceWatchReconnectTimer);
  const protocol = location.protocol === "https:" ? "wss:" : "ws:";
  const socket = new WebSocket(`${protocol}//${location.host}/ws/watch/workspace/${encodeURIComponent(slug)}`);
  workspaceWatchSocket = socket;
  workspaceWatchIntentionalClose = false;
  socket.addEventListener("open", () => {
    if (socket !== workspaceWatchSocket) return;
    socket.send(JSON.stringify({
      type: "authenticate",
      access_token: accessToken || null,
      client_id: workspaceWatchClientId,
    }));
    clearInterval(workspaceWatchPingTimer);
    workspaceWatchPingTimer = window.setInterval(() => {
      if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ type: "ping", nonce: Date.now() }));
    }, 10000);
  });
  socket.addEventListener("message", event => {
    if (socket !== workspaceWatchSocket) return;
    let message;
    try { message = JSON.parse(event.data); } catch { return; }
    if (message.type === "password_required") {
      workspaceWatchIntentionalClose = true;
      lockWorkspaceForPassword();
      return;
    }
    if (message.type === "password_changed") {
      workspaceWatchIntentionalClose = true;
      socket.close();
      return;
    }
    if (message.type === "error") {
      workspaceWatchIntentionalClose = true;
      socket.close();
      if (isResourceAccessError(message.message)) lockWorkspaceForPassword(message.message);
      else document.querySelector("#workspace-error").textContent = message.message || "Workspace connection error";
    }
  });
  socket.addEventListener("close", () => {
    if (socket !== workspaceWatchSocket) return;
    clearInterval(workspaceWatchPingTimer);
    workspaceWatchPingTimer = undefined;
    workspaceWatchSocket = undefined;
    if (!workspaceWatchIntentionalClose) scheduleWorkspaceWatchReconnect();
  });
  socket.addEventListener("error", () => {
    if (socket.readyState !== WebSocket.CLOSING && socket.readyState !== WebSocket.CLOSED) socket.close();
  });
}

function formatBytes(value) {
  const bytes = Math.max(0, Number(value) || 0);
  if (bytes < 1024) return `${formatNumber(bytes)} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let amount = bytes;
  let unit = -1;
  do { amount /= 1024; unit++; } while (amount >= 1024 && unit < units.length - 1);
  return `${formatNumber(amount, { maximumFractionDigits: amount >= 10 ? 0 : 1 })} ${units[unit]}`;
}
function noteStats(note) {
  return `<span>Participants: ${Number(note.participant_count) || 0}</span><span>Files: ${Number(note.file_count) || 0} (${formatBytes(note.file_size_bytes)})</span><span>Revisions: ${Number(note.revision_count) || 0}</span>`;
}
function formatDate(value) {
  if (value == null || value === "") return "—";
  let raw = String(value).trim();
  if (/^\d+$/.test(raw)) { const number = Number(raw); raw = raw.length <= 10 ? number * 1000 : number; }
  else if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?$/.test(raw)) raw = raw.replace(" ", "T") + "Z";
  const date = new Date(raw);
  return Number.isNaN(date.getTime()) ? "—" : formatDateTime(date);
}

function renderArchivedNotes(notes) {
  archivedNotesCache = Array.isArray(notes) ? notes : [];
  if (!archivedNotesCache.length) {
    archivedNotesList.innerHTML = `<p class="empty">${escapeHtml(t("workspace.archive.empty", {}, "No archived notes."))}</p>`;
    return;
  }
  archivedNotesList.innerHTML = archivedNotesCache.map(note => {
    const author = note.created_by || t("workspace.unknown", {}, "Unknown");
    return `<article class="archived-note-card">
      <div class="archived-note-card__copy">
        <strong>${escapeHtml(note.title)}</strong>
        <span>${escapeHtml(t("workspace.archive.archivedAt", { date: formatDate(note.deleted_at) }, `Archived: ${formatDate(note.deleted_at)}`))}</span>
        <small>${escapeHtml(t("workspace.archive.createdBy", { author }, `Created by: ${author}`))}</small>
      </div>
      <div class="archived-note-card__actions">
        <button class="secondary-button inline-button" type="button" data-restore-archived-note="${escapeHtml(note.slug)}">${escapeHtml(t("workspace.archive.restore", {}, "Restore"))}</button>
        <button class="secondary-button danger-button inline-button" type="button" data-purge-archived-note="${escapeHtml(note.slug)}">${escapeHtml(t("workspace.archive.purge", {}, "Delete permanently"))}</button>
      </div>
    </article>`;
  }).join("");
}

async function loadArchivedNotes() {
  archivedNotesList.innerHTML = `<p class="empty">${escapeHtml(t("common.loading", {}, "Loading…"))}</p>`;
  try {
    const notes = await api(`/api/workspaces/${encodeURIComponent(slug)}/archived-notes`);
    renderArchivedNotes(notes);
  } catch (error) {
    archivedNotesList.innerHTML = `<p class="form-message error">${escapeHtml(error.message)}</p>`;
    toast.danger(error.message, { title: t("workspace.archive.loadFailed", {}, "Could not load archived notes") });
  }
}
function setNotesView(view) {
  notesView = view === "table" ? "table" : "grid";
  localStorage.setItem(notesViewKey, notesView);
  notesList.classList.toggle("notes-grid", notesView === "grid");
  notesList.classList.toggle("notes-table", notesView === "table");
  document.querySelectorAll("[data-notes-view]").forEach(button => {
    const active = button.dataset.notesView === notesView;
    button.classList.toggle("active", active);
    button.setAttribute("aria-pressed", String(active));
  });
}
function deleteButton(note, inline = false) {
  const disabled = !note.can_delete;
  const classes = `note-delete-button${inline ? " note-delete-button--inline" : ""}`;
  const reason = !disabled
    ? `Delete ${note.title}`
    : note.protected
      ? "Protected note: only its owner can delete it"
      : "Read-write access is required to delete this note";
  return `<button class="${classes}" data-delete-note="${escapeHtml(note.slug)}" data-note-title="${escapeHtml(note.title)}" ${disabled ? "disabled" : ""} title="${escapeHtml(reason)}">Delete</button>`;
}
function transferButton(note, inline = false) {
  if (!note.can_transfer) return "";
  const pending = note.transfer_pending_to;
  const classes = `note-transfer-button${inline ? " note-transfer-button--inline" : ""}`;
  if (pending) {
    const label = t("workspace.transfer.withdraw", {}, "Withdraw");
    const hint = `${t("workspace.transfer.cancel", {}, "Cancel transfer")} · ${t("workspace.transfer.pendingHint", { user: pending }, `Waiting for ${pending} to accept`)}`;
    return `<button class="${classes} note-transfer-button--pending" type="button" data-cancel-transfer="${escapeHtml(note.slug)}" data-note-title="${escapeHtml(note.title)}" title="${escapeHtml(hint)}" aria-label="${escapeHtml(hint)}">${escapeHtml(label)}</button>`;
  }
  const label = t("workspace.transfer.action", {}, "Transfer");
  const hint = t("workspace.transfer.hint", { title: note.title }, `Transfer ${note.title} to another user`);
  return `<button class="${classes}" type="button" data-transfer-note="${escapeHtml(note.slug)}" data-note-title="${escapeHtml(note.title)}" title="${escapeHtml(hint)}">${escapeHtml(label)}</button>`;
}
function transferBadge(note) {
  if (!note.transfer_pending_to) return "";
  const text = t("workspace.transfer.pending", { user: note.transfer_pending_to }, `Awaiting ${note.transfer_pending_to}`);
  return `<span class="transfer-badge" data-i18n-ignore role="img" title="${escapeHtml(text)}" aria-label="${escapeHtml(text)}">⇄</span>`;
}
function noteActions(note, inline = false) {
  const transfer = transferButton(note, inline);
  if (inline) return `${transfer}${deleteButton(note, true)}`;
  return transfer ? `<div class="note-card-actions">${transfer}${deleteButton(note)}</div>` : deleteButton(note);
}
function favoriteButton(note, inline = false) {
  if (!accountSession) return "";
  const active = Boolean(note.favorite);
  const label = active
    ? t("favorites.remove", {}, "Remove from favorites")
    : t("favorites.add", {}, "Add to favorites");
  return `<button class="note-favorite-button${inline ? " note-favorite-button--inline" : ""}" type="button" data-favorite-note="${escapeHtml(note.slug)}" aria-pressed="${active}" title="${escapeHtml(label)}" aria-label="${escapeHtml(label)}"><span aria-hidden="true">${active ? "★" : "☆"}</span></button>`;
}
function updateFavoriteButton(button, active) {
  const favorite = Boolean(active);
  const label = favorite
    ? t("favorites.remove", {}, "Remove from favorites")
    : t("favorites.add", {}, "Add to favorites");
  button.setAttribute("aria-pressed", String(favorite));
  button.title = label;
  button.setAttribute("aria-label", label);
  const icon = button.querySelector("span");
  if (icon) icon.textContent = favorite ? "★" : "☆";
}
async function toggleNoteFavorite(button) {
  if (!accountSession) return;
  const note = notesCache.find(item => item.slug === button.dataset.favoriteNote);
  if (!note) return;
  const current = Boolean(note.favorite);
  button.disabled = true;
  try {
    const result = await api("/api/auth/favorites", {
      method: current ? "DELETE" : "PUT",
      body: JSON.stringify({ kind: "note", slug: note.slug, workspace_slug: slug }),
    });
    note.favorite = Boolean(result.favorite);
    document.querySelectorAll(`[data-favorite-note="${CSS.escape(note.slug)}"]`).forEach(target => updateFavoriteButton(target, note.favorite));
    toast.success(
      note.favorite
        ? t("favorites.added", {}, "Added to favorites.")
        : t("favorites.removed", {}, "Removed from favorites."),
      { title: t("favorites.title", {}, "Favorites") },
    );
  } catch (error) {
    if (error.status === 403) {
      try {
        const session = await validateCurrentSession();
        if (!session) {
          accountSession = null;
          renderNotes();
        }
      } catch {
        // A failed recheck is not evidence that the account session expired.
      }
    }
    toast.danger(error.message, { title: t("favorites.updateFailed", {}, "Could not update favorites") });
  } finally {
    if (button.isConnected) button.disabled = false;
  }
}
function selectCheckbox(note) {
  const label = t("workspace.bulk.selectNote", { title: note.title }, `Select ${note.title}`);
  const disabled = !note.can_transfer;
  return `<input type="checkbox" data-select-note="${escapeHtml(note.slug)}" ${selectedNotes.has(note.slug) ? "checked" : ""} ${disabled ? "disabled" : ""} aria-label="${escapeHtml(label)}" title="${escapeHtml(disabled ? t("workspace.bulk.notAllowed", {}, "You cannot move or transfer this note") : label)}">`;
}
function selectableNotes() {
  return notesCache.filter(note => note.can_transfer);
}
function updateBulkBar() {
  const toggle = document.querySelector("#notes-select-toggle");
  const bar = document.querySelector("#notes-bulk-bar");
  const canSelect = Boolean(accountSession) && selectableNotes().length > 0;
  if (!canSelect && selectMode) { selectMode = false; selectedNotes.clear(); }
  toggle.hidden = !canSelect;
  toggle.classList.toggle("active", selectMode);
  toggle.setAttribute("aria-pressed", String(selectMode));
  bar.hidden = !selectMode;
  for (const slugValue of [...selectedNotes]) {
    if (!notesCache.some(note => note.slug === slugValue && note.can_transfer)) selectedNotes.delete(slugValue);
  }
  const count = selectedNotes.size;
  document.querySelector("#notes-bulk-count").textContent = t("workspace.bulk.count", { count }, `Selected: ${count}`);
  bar.querySelector("[data-bulk-transfer]").disabled = count === 0;
  bar.querySelector("[data-bulk-move]").disabled = count === 0;
  const all = selectableNotes().every(note => selectedNotes.has(note.slug));
  bar.querySelector("[data-bulk-all]").textContent = all && count
    ? t("workspace.bulk.selectNone", {}, "Clear selection")
    : t("workspace.bulk.selectAll", {}, "Select all");
}
function renderNotes(notes = notesCache) {
  notesCache = notes;
  updateBulkBar();
  setNotesView(notesView);
  if (!notes.length) {
    notesList.innerHTML = '<p class="empty">No notes yet.</p>';
    return;
  }
  if (notesView === "table") {
    const favoriteHeader = accountSession ? '<th class="notes-table-favorite"><span class="sr-only">Favorites</span>★</th>' : "";
    const selectHeader = selectMode ? `<th class="notes-table-select"><span class="sr-only">${escapeHtml(t("workspace.bulk.select", {}, "Select"))}</span></th>` : "";
    notesList.innerHTML = `<div class="notes-table-scroll"><table><thead><tr>${selectHeader}${favoriteHeader}<th>Name</th><th>Created by</th><th>Participants</th><th>Files</th><th>Revisions</th><th>Status</th><th>Updated</th><th class="notes-table-actions">Actions</th></tr></thead><tbody>${notes.map(note => `
      <tr class="${selectedNotes.has(note.slug) ? "notes-table-row--selected" : ""}">
        ${selectMode ? `<td class="notes-table-select"><label class="note-select">${selectCheckbox(note)}</label></td>` : ""}
        ${accountSession ? `<td class="notes-table-favorite">${favoriteButton(note, true)}</td>` : ""}
        <td class="notes-table-name"><a class="note-table-link" href="${escapeHtml(safeAppUrl(note.url))}" title="${escapeHtml(note.title)}"><span class="note-list-inline-title${note.can_rename ? " note-list-inline-title--renamable" : ""}" ${note.can_rename ? `data-note-rename="${escapeHtml(note.slug)}" title="${escapeHtml(t("workspace.renameHint", {}, "Double-click to rename"))}"` : ""}>${escapeHtml(note.title)}</span></a></td>
        <td class="note-author"><span class="note-author-name" title="${escapeHtml(note.created_by || "Unknown")}">${escapeHtml(note.created_by || "Unknown")}</span></td>
        <td>${Number(note.participant_count) || 0}</td>
        <td>${Number(note.file_count) || 0} <span class="note-status">(${formatBytes(note.file_size_bytes)})</span></td>
        <td>${Number(note.revision_count) || 0}</td>
        <td>${note.protected ? '<span class="protect-badge">Protected</span>' : '<span class="note-status">Unprotected</span>'}${transferBadge(note)}</td>
        <td>${formatDate(note.updated_at)}</td>
        <td class="notes-table-actions">${noteActions(note, true)}</td>
      </tr>`).join("")}</tbody></table></div>`;
    return;
  }
  notesList.innerHTML = notes.map(note => `
    <article class="note-card-wrap${accountSession ? " note-card-wrap--favorite-enabled" : ""}${selectMode ? " note-card-wrap--selecting" : ""}${selectedNotes.has(note.slug) ? " note-card-wrap--selected" : ""}">
      ${selectMode ? `<label class="note-select note-select--card">${selectCheckbox(note)}</label>` : ""}
      <a class="note-card" href="${escapeHtml(safeAppUrl(note.url))}">
        <div class="note-card-title"><h3><span class="note-list-inline-title${note.can_rename ? " note-list-inline-title--renamable" : ""}" ${note.can_rename ? `data-note-rename="${escapeHtml(note.slug)}" title="${escapeHtml(t("workspace.renameHint", {}, "Double-click to rename"))}"` : ""}>${escapeHtml(note.title)}</span></h3>${note.protected ? '<span class="protect-badge">Protected</span>' : ''}${transferBadge(note)}</div>
        <div class="note-card-meta"><span>Created by: ${escapeHtml(note.created_by || "Unknown")}</span>${noteStats(note)}<span>Updated: ${formatDate(note.updated_at)}</span></div>
      </a>
      ${accountSession ? `<div class="note-card-favorite">${favoriteButton(note)}</div>` : ""}
      ${noteActions(note)}
    </article>`).join("");
}
function beginWorkspaceNoteRename(target, note) {
  if (!target || !note?.can_rename || target.querySelector("input")) return;
  const previous = note.title;
  const input = document.createElement("input");
  input.className = "note-title-inline-input";
  input.type = "text";
  input.maxLength = 80;
  input.value = previous;
  input.setAttribute("aria-label", t("workspace.renameLabel", {}, "Note name"));
  target.replaceChildren(input);
  target.classList.add("note-list-inline-title--editing");
  let finished = false;

  const restore = title => {
    if (!target.isConnected) return;
    target.classList.remove("note-list-inline-title--editing");
    target.textContent = title;
  };
  const finish = async save => {
    if (finished) return;
    finished = true;
    const next = input.value.trim();
    if (!save) { restore(previous); return; }
    if (!next) {
      restore(previous);
      toast.danger(t("workspace.renameEmpty", {}, "The note name cannot be empty."), { title: t("workspace.renameFailed", {}, "Could not rename note") });
      return;
    }
    if (next === previous) { restore(previous); return; }
    input.disabled = true;
    try {
      const result = await api(`/api/workspaces/${encodeURIComponent(slug)}/notes/${encodeURIComponent(note.slug)}/rename`, {
        method: "POST",
        body: JSON.stringify({ name: next, access_token: accessToken || null }),
      });
      note.title = result.title || next;
      note.updated_at = result.updated_at || note.updated_at;
      restore(note.title);
      toast.success(t("workspace.renamed", { title: note.title }, `Renamed to “${note.title}”.`), { title: t("workspace.renamedTitle", {}, "Note renamed") });
      await openWorkspace();
    } catch (error) {
      restore(previous);
      toast.danger(error.message, { title: t("workspace.renameFailed", {}, "Could not rename note") });
    }
  };

  input.addEventListener("click", event => { event.preventDefault(); event.stopPropagation(); });
  input.addEventListener("dblclick", event => { event.preventDefault(); event.stopPropagation(); });
  input.addEventListener("keydown", event => {
    if (event.key === "Enter") { event.preventDefault(); event.stopPropagation(); void finish(true); }
    else if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); void finish(false); }
  });
  input.addEventListener("blur", () => { void finish(true); }, { once: true });
  input.focus();
  input.select();
}

async function showSystemNotFound() {
  try {
    const response = await fetch(`${location.pathname.replace(/\/$/, "")}/__not_found__`, {
      cache: "no-store",
      credentials: "same-origin",
    });
    const html = await response.text();
    document.open();
    document.write(html);
    document.close();
  } catch {
    document.body.textContent = "404 Not Found";
  }
}
function renderNotesPagination(meta) {
  notesPagination.innerHTML = meta.total ? `<button type="button" data-page="${meta.page - 1}" ${meta.page <= 1 ? "disabled" : ""}>Previous</button><span>Page ${meta.page} of ${meta.total_pages} · ${meta.total} notes</span><button type="button" data-page="${meta.page + 1}" ${meta.page >= meta.total_pages ? "disabled" : ""}>Next</button>` : "";
}
async function openWorkspace() {
  try {
    const params = new URLSearchParams({ q: notesSearch.value.trim(), page: String(notesPage), per_page: notesPerPage.value });
    const data = await api(`/api/workspaces/${encodeURIComponent(slug)}/open?${params}`, { method: "POST", body: JSON.stringify({ access_token: accessToken || null }) });
    info = data.workspace;
    document.querySelector("#workspace-title").removeAttribute("data-i18n");
    document.querySelector("#workspace-title").textContent = info.title;
    document.querySelector("#workspace-url").textContent = location.pathname;
    document.title = `${info.title} · RustPad`;
    notesPage = data.pagination.page;
    notesCache = data.notes;
    renderNotes();
    renderNotesPagination(data.pagination);
    updateWorkspacePasswordControl();
    updateWorkspaceSettingsControl();
    workspaceLockedForPassword = false;
    workspaceContent.hidden = false;
    if (dialog.open) dialog.close();
    connectWorkspaceWatch();
  } catch (e) {
    if (info?.protected && isResourceAccessError(e)) {
      lockWorkspaceForPassword(e.message);
    } else if (e.status === 403 || e.status === 404) {
      await showSystemNotFound();
    } else document.querySelector("#workspace-error").textContent = e.message;
  }
}
async function init() {
  try {
    const headers = accessToken && accessToken !== "cookie" ? { Authorization: `Bearer ${accessToken}` } : {};
    info = await api(`/api/workspaces/${encodeURIComponent(slug)}`, { headers });
    // The title is not sent until the workspace password has been verified.
    if (info.title) {
      document.querySelector("#workspace-title").removeAttribute("data-i18n");
      document.querySelector("#workspace-title").textContent = info.title;
    }
    document.querySelector("#workspace-url").textContent = location.pathname;
    updateWorkspacePasswordControl();
    updateWorkspaceSettingsControl();
    if (info.protected && info.access_level === "none") lockWorkspaceForPassword("Enter the workspace password to continue.");
    else await openWorkspace();
  } catch (e) {
    if (e.status === 403 || e.status === 404) await showSystemNotFound();
    else document.querySelector("#workspace-error").textContent = e.message;
  }
}
document.querySelector("#password-form").addEventListener("submit", async e => {
  e.preventDefault();
  try {
    const password = document.querySelector("#open-password").value;
    const result = await api("/api/access-token", { method: "POST", body: JSON.stringify({ kind: "workspace", slug, password }) });
    setAccessToken("workspace", slug, result.granted);
    accessToken = getAccessToken("workspace", slug);
    document.querySelector("#open-password").value = "";
    document.querySelector("#password-error").textContent = "";
    await openWorkspace();
    toast.success("Workspace access has been unlocked.", { title: "Workspace unlocked" });
  } catch (error) { document.querySelector("#password-error").textContent = error.message; toast.danger(error.message, { title: "Could not unlock workspace" }); }
});
workspacePasswordForm.addEventListener("submit", async event => {
  event.preventDefault();
  const password = workspacePasswordInput.value;
  workspacePasswordError.textContent = "";
  if (password.length < 8) {
    workspacePasswordError.textContent = "Password must contain at least 8 characters.";
    return;
  }
  const submit = workspacePasswordForm.querySelector('button[type="submit"]');
  submit.disabled = true;
  try {
    await api(`/api/workspaces/${encodeURIComponent(slug)}/password`, {
      method: "POST",
      body: JSON.stringify({ password, client_id: workspaceWatchClientId }),
    });
    const result = await api("/api/access-token", {
      method: "POST",
      body: JSON.stringify({ kind: "workspace", slug, password }),
    });
    setAccessToken("workspace", slug, result.granted);
    accessToken = getAccessToken("workspace", slug);
    workspacePasswordInput.value = "";
    toast.success("Password protection is now enabled for this workspace.", { title: "Workspace protected" });
    await openWorkspace();
  } catch (error) {
    workspacePasswordError.textContent = error.message;
    toast.danger(error.message, { title: "Could not set workspace password" });
  } finally {
    submit.disabled = false;
  }
});
workspaceSettingsButton.addEventListener("click", () => {
  if (workspaceSettingsButton.hidden) return;
  const willOpen = workspaceSettingsForm.hidden;
  workspaceSettingsForm.hidden = !willOpen;
  workspaceSettingsButton.setAttribute("aria-expanded", String(willOpen));
  if (willOpen) {
    workspaceSettingsStatus.textContent = "";
    archiveDeletedNotesToggle.checked = Boolean(info?.archive_deleted_notes);
  }
});
archivedNotesButton.addEventListener("click", () => {
  if (!archivedNotesDialog.open) archivedNotesDialog.showModal();
  void loadArchivedNotes();
});
document.querySelector("#close-archived-notes").addEventListener("click", () => archivedNotesDialog.close());
archivedNotesDialog.addEventListener("click", event => {
  if (event.target === archivedNotesDialog) archivedNotesDialog.close();
});
archivedNotesList.addEventListener("click", async event => {
  const button = event.target.closest("[data-purge-archived-note]");
  if (!button) return;
  const noteSlug = button.dataset.purgeArchivedNote;
  const archivedNote = archivedNotesCache.find(note => note.slug === noteSlug);
  const title = archivedNote?.title || noteSlug;
  const confirmed = await askConfirm(
    t("workspace.archive.purgeAsk", { title }, `Permanently delete note “${title}”? Its history and files will be removed. This cannot be undone.`),
    {
      title: t("workspace.archive.purgeTitle", {}, "Delete archived note permanently"),
      confirmText: t("workspace.archive.purge", {}, "Delete permanently"),
      danger: true,
    },
  );
  if (!confirmed) return;
  button.disabled = true;
  try {
    await api(`/api/workspaces/${encodeURIComponent(slug)}/archived-notes/${encodeURIComponent(noteSlug)}`, { method: "DELETE" });
    toast.success(
      t("workspace.archive.purged", { title }, `The note "${title}" was permanently deleted.`),
      { title: t("workspace.archive.purgedTitle", {}, "Note deleted") },
    );
    await loadArchivedNotes();
  } catch (error) {
    toast.danger(error.message, { title: t("workspace.archive.purgeFailed", {}, "Could not delete note") });
    if (button.isConnected) button.disabled = false;
  }
});
archivedNotesList.addEventListener("click", async event => {
  const button = event.target.closest("[data-restore-archived-note]");
  if (!button) return;
  const noteSlug = button.dataset.restoreArchivedNote;
  const archivedNote = archivedNotesCache.find(note => note.slug === noteSlug);
  const title = archivedNote?.title || noteSlug;
  const confirmed = await askConfirm(
    t("workspace.archive.restoreAsk", { title }, `Restore note “${title}” to this workspace?`),
    {
      title: t("workspace.archive.restoreTitle", {}, "Restore archived note"),
      confirmText: t("workspace.archive.restore", {}, "Restore"),
    },
  );
  if (!confirmed) return;
  button.disabled = true;
  try {
    await api(`/api/workspaces/${encodeURIComponent(slug)}/archived-notes/${encodeURIComponent(noteSlug)}/restore`, { method: "POST" });
    toast.success(
      t("workspace.archive.restored", { title }, `The note "${title}" was restored.`),
      { title: t("workspace.archive.restoredTitle", {}, "Note restored") },
    );
    await Promise.all([loadArchivedNotes(), openWorkspace()]);
  } catch (error) {
    toast.danger(error.message, { title: t("workspace.archive.restoreFailed", {}, "Could not restore note") });
    if (button.isConnected) button.disabled = false;
  }
});

workspaceSettingsForm.addEventListener("submit", async event => {
  event.preventDefault();
  workspaceSettingsStatus.textContent = "";
  const submit = workspaceSettingsForm.querySelector('button[type="submit"]');
  submit.disabled = true;
  try {
    const updated = await api(`/api/workspaces/${encodeURIComponent(slug)}/settings`, {
      method: "POST",
      body: JSON.stringify({ archive_deleted_notes: archiveDeletedNotesToggle.checked }),
    });
    info = { ...info, ...updated };
    updateWorkspaceSettingsControl();
    workspaceSettingsStatus.textContent = info.archive_deleted_notes
      ? t("workspace.settings.archiveEnabled", {}, "Deleted notes will be archived in the database.")
      : t("workspace.settings.archiveDisabled", {}, "Deleted notes will be permanently removed.");
    workspaceSettingsForm.hidden = true;
    workspaceSettingsButton.setAttribute("aria-expanded", "false");
    toast.success(
      t("workspace.settings.saved", {}, "Workspace deletion policy saved."),
      { title: t("workspace.settings.title", {}, "Workspace settings") },
    );
  } catch (error) {
    workspaceSettingsStatus.textContent = error.message;
    toast.danger(error.message, { title: t("workspace.settings.saveFailed", {}, "Could not save workspace settings") });
  } finally {
    submit.disabled = false;
  }
});
function updateNoteProtectionExplanation() {
  const message = document.querySelector("#note-archive-explanation");
  if (!message) return;
  message.textContent = info?.archive_deleted_notes
    ? t("workspace.noteProtection.archiveEnabled", {}, "Archiving is enabled: authorized deletion moves the note, its history and files to Archived notes. The workspace owner can restore it.")
    : t("workspace.noteProtection.archiveDisabled", {}, "Archiving is disabled: authorized deletion permanently removes the note and its files. Enable archiving in Workspace settings if recovery is important.");
}
document.querySelector("#new-note-button").addEventListener("click", () => {
  updateNoteProtectionExplanation();
  document.querySelector("#note-dialog").showModal();
});
document.querySelector("#cancel-note").addEventListener("click", () => document.querySelector("#note-dialog").close());
document.querySelector("#note-form").addEventListener("submit", async e => {
  e.preventDefault();
  const error = document.querySelector("#note-error"); error.textContent = "";
  try {
    const note = await api(`/api/workspaces/${encodeURIComponent(slug)}/notes`, {
      method: "POST",
      body: JSON.stringify({ name: document.querySelector("#note-name").value, access_token: accessToken || null, protect: document.querySelector("#note-protect").checked, created_by: nickname || null })
    });
    location.assign(safeAppUrl(note.url));
  } catch (err) { error.textContent = err.message; toast.danger(err.message, { title: "Could not create note" }); }
});
notesList.addEventListener("click", async event => {
  const activeInput = event.target.closest(".note-title-inline-input");
  if (activeInput) {
    event.preventDefault();
    event.stopPropagation();
    return;
  }
  const editingTitle = notesList.querySelector(".note-list-inline-title--editing");
  if (editingTitle) {
    event.preventDefault();
    return;
  }
  const checkbox = event.target.closest("[data-select-note]");
  if (checkbox) {
    if (checkbox.checked) selectedNotes.add(checkbox.dataset.selectNote);
    else selectedNotes.delete(checkbox.dataset.selectNote);
    renderNotes();
    return;
  }
  if (selectMode && !event.target.closest("button")) {
    const holder = event.target.closest(".note-card-wrap, tr");
    const box = holder?.querySelector("[data-select-note]");
    if (box) {
      event.preventDefault();
      if (!box.disabled) {
        if (selectedNotes.has(box.dataset.selectNote)) selectedNotes.delete(box.dataset.selectNote);
        else selectedNotes.add(box.dataset.selectNote);
        renderNotes();
      }
      return;
    }
  }
  const renameTarget = event.target.closest("[data-note-rename]");
  if (renameTarget) {
    const note = notesCache.find(item => item.slug === renameTarget.dataset.noteRename);
    if (note?.can_rename) {
      event.preventDefault();
      clearTimeout(noteTitleOpenTimer);
      if (event.detail >= 2) {
        noteTitleOpenTimer = 0;
        beginWorkspaceNoteRename(renameTarget, note);
      } else {
        noteTitleOpenTimer = window.setTimeout(() => {
          noteTitleOpenTimer = 0;
          location.assign(safeAppUrl(note.url));
        }, 400);
      }
      return;
    }
  }
  const favorite = event.target.closest("[data-favorite-note]");
  if (favorite) {
    event.preventDefault();
    await toggleNoteFavorite(favorite);
    return;
  }
  const transfer = event.target.closest("[data-transfer-note]");
  if (transfer) {
    event.preventDefault();
    openTransferDialog(transfer.dataset.transferNote, transfer.dataset.noteTitle);
    return;
  }
  const cancelTransfer = event.target.closest("[data-cancel-transfer]");
  if (cancelTransfer) {
    event.preventDefault();
    await cancelNoteTransfer(cancelTransfer);
    return;
  }
  const button = event.target.closest("[data-delete-note]");
  if (!button) return;
  const title = button.dataset.noteTitle;
  const archive = Boolean(info?.archive_deleted_notes);
  const message = archive
    ? `Delete note “${title}”? It will be archived and hidden from this workspace, but kept in the database.`
    : `Delete note “${title}”? This cannot be undone.`;
  if (!await askConfirm(message, { title: "Delete note", confirmText: archive ? "Archive" : "Delete", danger: true })) return;
  button.disabled = true;
  try {
    const result = await api(`/api/workspaces/${encodeURIComponent(slug)}/notes/${encodeURIComponent(button.dataset.deleteNote)}`, {
      method: "DELETE", body: JSON.stringify({ access_token: accessToken || null })
    });
    toast.success(
      result.archived ? `The note "${title}" was archived.` : `The note "${title}" was deleted.`,
      { title: result.archived ? "Note archived" : "Note deleted" },
    );
    await openWorkspace();
  } catch (error) { toast.danger(error.message, { title: "Could not delete note" }); button.disabled = false; }
});
const transferDialog = document.querySelector("#transfer-note-dialog");
const transferForm = document.querySelector("#transfer-note-form");
const transferRecipient = document.querySelector("#transfer-note-recipient");
const transferError = document.querySelector("#transfer-note-error");
let transferNoteSlug = "";
let transferNoteTitle = "";
let transferBulkSlugs = [];
function openTransferDialog(noteSlug, title, bulkSlugs = []) {
  transferNoteSlug = noteSlug;
  transferNoteTitle = title || noteSlug;
  transferBulkSlugs = bulkSlugs;
  transferRecipient.value = "";
  transferError.textContent = "";
  document.querySelector("#transfer-note-copy").textContent = bulkSlugs.length
    ? t("workspace.bulk.transferCopy", { count: bulkSlugs.length }, `Hand ${bulkSlugs.length} selected notes over to another RustPad user.`)
    : t(
      "workspace.transfer.copy",
      { title: transferNoteTitle },
      `Hand the whole note “${transferNoteTitle}” over to another RustPad user.`,
    );
  transferDialog.showModal();
  transferRecipient.focus();
}
document.querySelector("#cancel-transfer-note").addEventListener("click", () => transferDialog.close());
transferDialog.addEventListener("click", event => { if (event.target === transferDialog) transferDialog.close(); });
transferForm.addEventListener("submit", async event => {
  event.preventDefault();
  transferError.textContent = "";
  const recipient = transferRecipient.value.trim();
  if (!recipient) return;
  const submit = transferForm.querySelector('button[type="submit"]');
  submit.disabled = true;
  if (transferBulkSlugs.length) {
    try {
      const { done, failed } = await runBulk(transferBulkSlugs, noteSlug => api(`/api/workspaces/${encodeURIComponent(slug)}/notes/${encodeURIComponent(noteSlug)}/transfer`, {
        method: "POST",
        body: JSON.stringify({ recipient, access_token: accessToken || null }),
      }));
      if (done) transferDialog.close();
      reportBulk(done, failed, {
        success: t("workspace.bulk.transferred", { count: done, user: recipient }, `${done} notes are waiting for ${recipient} to accept them.`),
        title: t("workspace.transfer.sentTitle", {}, "Transfer sent"),
        failedTitle: t("workspace.transfer.failed", {}, "Could not transfer note"),
      }, transferError);
    } finally {
      submit.disabled = false;
    }
    return;
  }
  try {
    const result = await api(`/api/workspaces/${encodeURIComponent(slug)}/notes/${encodeURIComponent(transferNoteSlug)}/transfer`, {
      method: "POST",
      body: JSON.stringify({ recipient, access_token: accessToken || null }),
    });
    transferDialog.close();
    const user = result.recipient || recipient;
    toast.success(
      result.email_sent
        ? t("workspace.transfer.sentEmail", { title: transferNoteTitle, user }, `“${transferNoteTitle}” is waiting for ${user} to accept it. They were notified by e-mail.`)
        : t("workspace.transfer.sent", { title: transferNoteTitle, user }, `“${transferNoteTitle}” is waiting for ${user} to accept it in My notes.`),
      { title: t("workspace.transfer.sentTitle", {}, "Transfer sent") },
    );
    await openWorkspace();
  } catch (error) {
    transferError.textContent = error.message;
    toast.danger(error.message, { title: t("workspace.transfer.failed", {}, "Could not transfer note") });
  } finally {
    submit.disabled = false;
  }
});
async function cancelNoteTransfer(button) {
  const title = button.dataset.noteTitle;
  const confirmed = await askConfirm(
    t("workspace.transfer.cancelAsk", { title }, `Cancel the pending transfer of “${title}”?`),
    { title: t("workspace.transfer.cancel", {}, "Cancel transfer"), confirmText: t("workspace.transfer.cancel", {}, "Cancel transfer") },
  );
  if (!confirmed) return;
  button.disabled = true;
  try {
    await api(`/api/workspaces/${encodeURIComponent(slug)}/notes/${encodeURIComponent(button.dataset.cancelTransfer)}/transfer`, {
      method: "DELETE",
      body: JSON.stringify({ access_token: accessToken || null }),
    });
    toast.success(
      t("workspace.transfer.cancelled", { title }, `The transfer of “${title}” was cancelled.`),
      { title: t("workspace.transfer.cancelledTitle", {}, "Transfer cancelled") },
    );
    await openWorkspace();
  } catch (error) {
    toast.danger(error.message, { title: t("workspace.transfer.cancelFailed", {}, "Could not cancel transfer") });
    if (button.isConnected) button.disabled = false;
  }
}
async function runBulk(slugs, action) {
  let done = 0;
  const failed = [];
  for (const noteSlug of slugs) {
    try {
      await action(noteSlug);
      done += 1;
      selectedNotes.delete(noteSlug);
    } catch (error) {
      const note = notesCache.find(item => item.slug === noteSlug);
      failed.push(`${note?.title || noteSlug}: ${error.message}`);
    }
  }
  await openWorkspace();
  return { done, failed };
}
function reportBulk(done, failed, labels, errorElement) {
  if (done) toast.success(labels.success, { title: labels.title });
  if (failed.length) {
    const message = failed.join("\n");
    if (errorElement) errorElement.textContent = message;
    toast.danger(message, { title: labels.failedTitle, duration: 9000 });
  }
}
const moveDialog = document.querySelector("#move-notes-dialog");
const moveForm = document.querySelector("#move-notes-form");
const moveDestination = document.querySelector("#move-notes-destination");
const moveError = document.querySelector("#move-notes-error");
let moveSlugs = [];
async function openMoveDialog(slugs) {
  moveSlugs = slugs;
  moveError.textContent = "";
  document.querySelector("#move-notes-copy").textContent = t("workspace.move.copy", { count: slugs.length }, `Move ${slugs.length} selected notes to another workspace.`);
  moveDestination.innerHTML = `<option value="">${escapeHtml(t("common.loading", {}, "Loading…"))}</option>`;
  moveDialog.showModal();
  try {
    const destinations = (await api("/api/auth/note-move-destinations")).filter(item => item.slug !== slug);
    moveDestination.innerHTML = destinations.length
      ? destinations.map(item => `<option value="${escapeHtml(item.slug)}">${escapeHtml(item.title)}</option>`).join("")
      : `<option value="">${escapeHtml(t("workspace.move.none", {}, "No other workspace you can write to"))}</option>`;
    moveForm.querySelector('button[type="submit"]').disabled = !destinations.length;
  } catch (error) {
    moveError.textContent = error.message;
  }
}
document.querySelector("#cancel-move-notes").addEventListener("click", () => moveDialog.close());
moveDialog.addEventListener("click", event => { if (event.target === moveDialog) moveDialog.close(); });
moveForm.addEventListener("submit", async event => {
  event.preventDefault();
  const target = moveDestination.value;
  if (!target) return;
  const targetTitle = moveDestination.selectedOptions[0]?.textContent || target;
  const submit = moveForm.querySelector('button[type="submit"]');
  submit.disabled = true;
  moveError.textContent = "";
  try {
    const { done, failed } = await runBulk(moveSlugs, noteSlug => api(`/api/workspaces/${encodeURIComponent(slug)}/notes/${encodeURIComponent(noteSlug)}/move`, {
      method: "POST",
      body: JSON.stringify({ workspace_slug: target, access_token: accessToken || null }),
    }));
    if (done) moveDialog.close();
    reportBulk(done, failed, {
      success: t("workspace.move.moved", { count: done, workspace: targetTitle }, `${done} notes moved to ${targetTitle}.`),
      title: t("workspace.move.movedTitle", {}, "Notes moved"),
      failedTitle: t("workspace.move.failed", {}, "Could not move note"),
    }, moveError);
  } finally {
    submit.disabled = false;
  }
});
document.querySelector("#notes-select-toggle").addEventListener("click", () => {
  selectMode = !selectMode;
  selectedNotes.clear();
  renderNotes();
});
document.querySelector("#notes-bulk-bar").addEventListener("click", event => {
  const button = event.target.closest("button");
  if (!button || button.disabled) return;
  if (button.matches("[data-bulk-done]")) {
    selectMode = false;
    selectedNotes.clear();
    renderNotes();
  } else if (button.matches("[data-bulk-all]")) {
    const selectable = selectableNotes();
    const all = selectable.every(note => selectedNotes.has(note.slug));
    selectedNotes.clear();
    if (!all) selectable.forEach(note => selectedNotes.add(note.slug));
    renderNotes();
  } else if (button.matches("[data-bulk-transfer]")) {
    openTransferDialog("", "", [...selectedNotes]);
  } else if (button.matches("[data-bulk-move]")) {
    void openMoveDialog([...selectedNotes]);
  }
});
document.querySelectorAll("[data-notes-view]").forEach(button => button.addEventListener("click", () => {
  if (button.dataset.notesView === notesView) return;
  notesView = button.dataset.notesView;
  renderNotes();
}));
notesSearch.addEventListener("input", () => { clearTimeout(notesSearchTimer); notesSearchTimer = setTimeout(() => { notesPage = 1; openWorkspace(); }, 250); });
notesPerPage.addEventListener("change", () => {
  try { localStorage.setItem(notesPerPageKey, notesPerPage.value); } catch { /* storage may be blocked */ }
  notesPage = 1;
  openWorkspace();
});
notesPagination.addEventListener("click", event => { const button = event.target.closest("[data-page]"); if (!button || button.disabled) return; notesPage = Number(button.dataset.page) || 1; openWorkspace(); });
document.querySelector("#copy-workspace-link").addEventListener("click", async () => {
  try { await copyText(new URL(location.pathname, location.origin).href); toast.success("Workspace link copied to the clipboard.", { title: "Link copied" }); }
  catch (e) { toast.danger(e.message, { title: "Could not copy workspace link" }); }
});
async function startAuthorizedWorkspace() {
  const loading = window.__RUSTPAD_LOADING__;
  document.querySelector("#workspace-startup-error")?.setAttribute("hidden", "");
  try {
    const session = await validateCurrentSession();
    accountSession = session;
    nickname = session?.nickname || getNickname();

    if (!nickname) {
      loading?.complete("access");
      workspaceContent.hidden = true;
      if (!identityDialog.open) identityDialog.showModal();
      loading?.skip("files");
      loading?.ready();
      return;
    }

    accessToken = shareToken || getAccessToken("workspace", slug);
    workspaceContent.hidden = false;
    await init();
    loading?.complete("access");
    if (workspaceLockedForPassword) loading?.skip("files");
    else loading?.complete("files");
    loading?.ready();
  } catch (error) {
    loading?.fail(error);
    console.error("Workspace initialization failed", error);
    workspaceContent.hidden = true;
    const panel = document.querySelector("#workspace-startup-error");
    const message = document.querySelector("#workspace-startup-message");
    if (message) message.textContent = `${t("workspace.connectionError", {}, "Workspace connection error")}: ${error?.message || "Please retry."}`;
    if (panel) panel.hidden = false;
  }
}

document.querySelector("#workspace-startup-retry")?.addEventListener("click", async event => {
  const button = event.currentTarget;
  button.disabled = true;
  try { await startAuthorizedWorkspace(); }
  finally { button.disabled = false; }
});

bindIdentityDialog({
  dialog: identityDialog,
  onIdentity: async (value, session) => {
    nickname = value;
    accountSession = session;
    accessToken = shareToken || getAccessToken("workspace", slug);
    workspaceContent.hidden = false;
    await init();
  },
});
identityDialog.addEventListener("close", () => {
  if (!nickname) queueMicrotask(() => {
    workspaceContent.hidden = true;
    if (!identityDialog.open) identityDialog.showModal();
  });
});

dialog.addEventListener("cancel", event => {
  if (workspaceLockedForPassword) {
    event.preventDefault();
    document.querySelector("#open-password")?.focus();
  }
});

window.addEventListener("rustpad:session-change", event => {
  if (event.detail?.session) return;
  if (!accountSession) return;
  accountSession = null;
  renderNotes();
});
window.addEventListener("beforeunload", stopWorkspaceWatch);

setNotesView(notesView);
startAuthorizedWorkspace();
