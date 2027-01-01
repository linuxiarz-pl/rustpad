/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

import { installGlobalDiagnostics, logInfo } from "@rustpad/logger";
import { api } from "@rustpad/api";
installGlobalDiagnostics();

import { applyAuthorshipEdit, authorshipOwners, lineAuthors, mapSelectionThroughEdit, parseAuthorship, renderAuthorshipLayer, replaceAuthorshipOwner, serializeAuthorship, syncAuthorshipLayer } from "@rustpad/authorship";
import { identityOperation, operationFromEdit } from "@rustpad/collaboration";
import { CollaborationRevisionGapError, CollaborationSession } from "@rustpad/collaboration-session";
import { copyText } from "@rustpad/clipboard";
import { lineFromHash, lineLink, lineStartOffset } from "@rustpad/line-links";
import { buildLineStarts, createVirtualEditorLayers, VIRTUAL_LINE_THRESHOLD } from "@rustpad/virtual-editor-layers";
import { createEditorWrapLayout, offsetAtSourceLine, sourceLineAtOffset } from "@rustpad/editor-wrap";
import { applyFormat, bindFormatShortcuts, bindIndentationShortcuts } from "@rustpad/editor-format";
import { createMentionAutocomplete } from "@rustpad/mention-autocomplete";
import { createMentionNavigator } from "@rustpad/mention-navigation";
import { updateImageAliasInLineBySource } from "@rustpad/image-alias";
import { previewEditingHost } from "@rustpad/preview-edit";
import { createRenderQueue } from "@rustpad/render-queue";
import { reconcileChildren } from "@rustpad/dom-reconcile";
import { alignPreviewLineNumbers, renderMarkdown, setMarkdownFiles, setMarkdownMentions, unresolvedMarkdownFileAliases } from "@rustpad/markdown";
import { getNickname, getGuestId, getAuthToken, getAccessToken, setAccessToken } from "@rustpad/session";
import { bindIdentityDialog, validateCurrentSession } from "@rustpad/auth-ui";
import { bindNoteFiles } from "@rustpad/note-files";
import { currentShareUrl, readEditorState, writeEditorState } from "@rustpad/url-state";
import { toast } from "@rustpad/toast";
import { formatDateTime, formatNumber, formatTime, getLocale, t, tp, translateSource } from "@rustpad/i18n";
import { getTheme } from "@rustpad/theme";
import { isResourceAccessError, replaceDocument } from "@rustpad/security";
import { syncSelectControl } from "@rustpad/select";
import { loadHighlight, loadMediaPlayer, loadMermaid } from "@rustpad/vendor-libs";
import { updateInfrastructureResponsiveLayout, finalizeInfrastructureSvg, setInfrastructureNodeDensity, setInfrastructureLayoutDensity, updateInfrastructureZoomDirective } from "@rustpad/infrastructure";

export function startNoteEditor(adapter) {
  const editor = document.querySelector("#editor"), preview = document.querySelector("#preview"), editorWorkspace = document.querySelector("#editor-workspace"), gutter = document.querySelector("#line-gutter"), ownerLabels = document.querySelector("#owner-labels"), authorshipLayer = document.querySelector("#authorship-layer"), documentTitle = document.querySelector("#document-title");
  const modeToggle = document.querySelector("#mode-toggle"), toolbarCollapseToggle = document.querySelector("#toolbar-collapse-toggle"), navbarCollapseToggle = document.querySelector("#navbar-collapse-toggle"), passwordDialog = document.querySelector("#password-dialog"), identityDialog = document.querySelector("#identity-dialog");
  const accessLevel = document.querySelector("#access-level"), roomDetails = document.querySelector("#room-details"), roomUsers = document.querySelector("#room-users"), roomCount = document.querySelector("#room-count"), socketLatency = document.querySelector("#socket-latency"), mobileConnectionDetails = document.querySelector("#mobile-connection-details"), chatMessages = document.querySelector("#chat-messages"), chatForm = document.querySelector("#chat-form"), chatInput = document.querySelector("#chat-input"), chatUnread = document.querySelector("#chat-unread"), mobileChatUnread = document.querySelector("#mobile-chat-unread"), connectionNotice = document.querySelector("#connection-notice"), connectionNoticeTitle = document.querySelector("#connection-notice-title"), connectionNoticeMessage = document.querySelector("#connection-notice-message");
  const saveState = document.querySelector("#save-state"), favoriteToggle = document.querySelector("#favorite-toggle");
  editor.readOnly = true;
  let unreadChat = 0;
  const compactToggle = document.querySelector("#compact-toggle"), lineLinksToggle = document.querySelector("#line-links-toggle"), authorshipColorsToggle = document.querySelector("#authorship-colors-toggle"), authorshipColorsLabel = document.querySelector("#authorship-colors-label"), wrapToggle = document.querySelector("#editor-wrap-toggle"), wrapLabel = document.querySelector("#editor-wrap-label"), publicPageEnabled = document.querySelector("#public-page-enabled"), publicTaskUpdates = document.querySelector("#public-task-updates"), unprotectPublicPage = document.querySelector("#unprotect-public-page"), participantBadges = document.querySelector("#participant-badges"), fontFamily = document.querySelector("#font-family"), fontSize = document.querySelector("#font-size"), currentUser = document.querySelector("#current-user"), userColorPicker = document.querySelector("#user-color-picker"), mobileColorPicker = document.querySelector("#mobile-color-picker"), useGlobalColorButton = document.querySelector("#use-global-color");
  const mobileFontFamily = document.querySelector("#mobile-font-family"), mobileFontSize = document.querySelector("#mobile-font-size"), mobileLineToggle = document.querySelector("#mobile-line-numbers-toggle"), mobilePreviewLineToggle = document.querySelector("#mobile-preview-line-numbers-toggle"), mobileCompactToggle = document.querySelector("#mobile-compact-toggle"), mobileLineLinksToggle = document.querySelector("#mobile-line-links-toggle");
  const shareToken = new URLSearchParams(location.search).get("share");
  const notePreferenceKey = name => `rustpad:${name}:${location.pathname}`;
  let toolbarCollapsed = localStorage.getItem(notePreferenceKey("toolbar-collapsed")) === "on";
  let navbarCollapsed = localStorage.getItem(notePreferenceKey("navbar-collapsed")) === "on";
  const collaborationClientId = typeof crypto.randomUUID === "function"
    ? crypto.randomUUID().replaceAll("-", "")
    : `${Date.now().toString(36)}${Math.random().toString(36).slice(2)}`;
  const collaboration = new CollaborationSession(collaborationClientId);
  const bootLoading = window.__RUSTPAD_LOADING__;
  let bootDocumentReady = false;
  let bootFilesReady = false;
  let bootFinishing = false;

  function releaseBootForAccessDialog() {
    if (!bootLoading || bootFinishing) return;
    bootFinishing = true;
    bootLoading.complete("access");
    bootLoading.skip("files");
    bootLoading.ready();
  }
  let accessToken = shareToken || getAccessToken(adapter.access.kind, adapter.access.key), password = "", nickname = getNickname(), info, socket, saveTimer, applyingRemote = false, applyingHistory = false, resourceUnlocked = false, uiState = readEditorState(), authorship = parseAuthorship("", "[]"), previousContent = "", globalColor = "", noteColor = "", presenceUsers = [], authorshipMode = "simple", authorshipColorsEnabled = true, wrapEnabled = false, lastRevealedLineHash = "", lastRevealedHeadingHash = "", flushRequested = false, accountSession = null;
  let editorSettingsSaveTimer, editorSettingsSaveInFlight = false, pendingPersonalSettingsSave = false, pendingAuthorshipSettingsSave = false, connectionNoticeTimer = 0, connectionWasInterrupted = false;
  let pendingPreviewViewport = null;
  const editHistory = {
    entries: [],
    index: -1,
    lastKind: "",
    lastRecordedAt: 0,
    snapshot() {
      return {
        content: editor.value,
        ownerMap: serializeAuthorship(authorship, editor.value.length),
        selectionStart: editor.selectionStart,
        selectionEnd: editor.selectionEnd,
        selectionDirection: editor.selectionDirection,
        scrollTop: editor.scrollTop,
        scrollLeft: editor.scrollLeft,
      };
    },
    reset() {
      this.entries = [this.snapshot()];
      this.index = 0;
      this.lastKind = "";
      this.lastRecordedAt = 0;
    },
    syncCurrent() {
      if (this.index < 0) {
        this.reset();
        return;
      }
      this.entries[this.index] = this.snapshot();
    },
    record(inputType = "") {
      const snapshot = this.snapshot();
      if (this.index < 0) {
        this.entries = [snapshot];
        this.index = 0;
        return;
      }
      if (this.entries[this.index]?.content === snapshot.content) {
        this.entries[this.index] = snapshot;
        return;
      }
      if (this.index < this.entries.length - 1) this.entries.splice(this.index + 1);
      const kind = inputType === "insertText" || inputType === "insertCompositionText"
        ? "typing"
        : inputType === "deleteContentBackward" || inputType === "deleteContentForward"
          ? "deleting"
          : "action";
      const now = Date.now();
      const merge = kind !== "action" && kind === this.lastKind && now - this.lastRecordedAt < 900 && this.index > 0;
      if (merge) this.entries[this.index] = snapshot;
      else {
        this.entries.push(snapshot);
        this.index += 1;
        if (this.entries.length > 100) {
          this.entries.shift();
          this.index -= 1;
        }
      }
      this.lastKind = kind;
      this.lastRecordedAt = now;
    },
    move(offset) {
      if (!canEditDocument()) return false;
      const nextIndex = this.index + offset;
      if (nextIndex < 0 || nextIndex >= this.entries.length) return false;
      this.index = nextIndex;
      this.lastKind = "";
      this.lastRecordedAt = 0;
      restoreHistorySnapshot(this.entries[this.index]);
      return true;
    },
    undo() { return this.move(-1); },
    redo() { return this.move(1); },
  };
  const compactLayoutQuery = window.matchMedia("(max-width: 1499px)");
  const singlePaneQuery = window.matchMedia("(max-width: 760px) and (orientation: landscape)");
  let compactView = uiState.view === "preview" ? "preview" : "edit";
  let renderedView = singlePaneQuery.matches ? compactView : uiState.view;
  let refreshFilesForAliases = () => { };
  let aliasRefreshTimer = 0;
  let lastUnresolvedAliasKey = "";
  let markdownFileSignature = "";
  function updateMarkdownFiles(files, { rerender = false } = {}) {
    const normalized = (Array.isArray(files) ? files : []).map(file => ({
      filename: String(file?.filename || ""),
      url: String(file?.url || ""),
      mime_type: String(file?.mime_type || ""),
    })).sort((left, right) => left.filename.localeCompare(right.filename));
    const nextSignature = JSON.stringify(normalized);
    const changed = nextSignature !== markdownFileSignature;
    markdownFileSignature = nextSignature;
    setMarkdownFiles(normalized);
    if (rerender && changed) render();
  }
  function scheduleAliasFileRefresh(content) {
    const key = unresolvedMarkdownFileAliases(content).sort().join("\u0000");
    if (!key) {
      lastUnresolvedAliasKey = "";
      return;
    }
    if (key === lastUnresolvedAliasKey) return;
    lastUnresolvedAliasKey = key;
    clearTimeout(aliasRefreshTimer);
    aliasRefreshTimer = window.setTimeout(() => refreshFilesForAliases(), 200);
  }
  const lineToggle = document.querySelector("#line-numbers-toggle"), previewLineToggle = document.querySelector("#preview-line-numbers-toggle"); lineToggle.checked = localStorage.getItem(notePreferenceKey("line-numbers")) !== "off";
  previewLineToggle.checked = localStorage.getItem(notePreferenceKey("preview-line-numbers")) === "on";
  compactToggle.checked = localStorage.getItem(notePreferenceKey("compact")) !== "off";
  lineLinksToggle.checked = localStorage.getItem(notePreferenceKey("line-links")) === "on";
  fontFamily.value = localStorage.getItem(notePreferenceKey("font-family")) || "mono";
  fontSize.value = localStorage.getItem(notePreferenceKey("font-size")) || "14";
  authorshipColorsToggle.checked = authorshipColorsEnabled;
  wrapToggle.checked = wrapEnabled;
  function syncMobileEditorControls() {
    if (mobileFontFamily) mobileFontFamily.value = fontFamily.value;
    if (mobileFontSize) mobileFontSize.value = fontSize.value;
    if (mobileLineToggle) mobileLineToggle.checked = lineToggle.checked;
    if (mobilePreviewLineToggle) mobilePreviewLineToggle.checked = previewLineToggle.checked;
    if (mobileCompactToggle) mobileCompactToggle.checked = compactToggle.checked;
    if (mobileLineLinksToggle) mobileLineLinksToggle.checked = lineLinksToggle.checked;
    syncSelectControl(fontFamily);
    syncSelectControl(fontSize);
    if (mobileFontFamily) syncSelectControl(mobileFontFamily);
    if (mobileFontSize) syncSelectControl(mobileFontSize);
  }
  syncMobileEditorControls();
  function applyEditorWrap() {
    editor.wrap = wrapEnabled ? "soft" : "off";
    document.body.classList.toggle("editor-wrap-enabled", wrapEnabled);
    wrapToggle.checked = wrapEnabled;
    wrapLabel.textContent = wrapEnabled
      ? t("editor.wrapOn", {}, "Wrap on") : t("editor.wrapOff", {}, "Wrap off");
  }
  function updateAuthorshipControls() {
    const canManage = info?.can_manage_authorship === true;
    authorshipColorsToggle.checked = authorshipColorsEnabled;
    authorshipColorsToggle.disabled = !canManage;
    authorshipColorsLabel.textContent = authorshipColorsEnabled
      ? t("editor.colorsOn", {}, "Colors on") : t("editor.colorsOff", {}, "Colors off");
    wrapToggle.disabled = !canManage;
    applyEditorWrap();
    document.querySelectorAll("[data-authorship-mode]").forEach(button => {
      button.classList.toggle("active", button.dataset.authorshipMode === authorshipMode);
      button.disabled = !canManage;
    });
    const controls = document.querySelector(".authorship-controls");
    if (controls) controls.title = canManage ? "Global authorship settings" : "Only the owner can change authorship settings";
  }
  function setDocumentReadOnly(readOnly, label = "Read only") {
    editor.readOnly = readOnly;
    document.body.classList.toggle("document-read-only", readOnly);
    if (!readOnly) return;
    mentionAutocomplete.close();
    clearTimeout(saveTimer);
    saveState.textContent = label;
    const activePreviewEdit = preview.querySelector('.preview-editable[contenteditable="true"]');
    if (activePreviewEdit) deactivatePreviewEdit(activePreviewEdit);
  }
  function canEditDocument() { return !editor.readOnly; }
  function defaultColorFor(name) { let h = 0; for (const c of name || "?") h = (h * 31 + c.charCodeAt(0)) % 360; return `hsl(${h} 70% 62%)`; }
  function ownerParts(owner) { const raw = String(owner || ""); const split = raw.lastIndexOf("\u001f"); return split < 0 ? { name: raw, color: "" } : { name: raw.slice(0, split), color: raw.slice(split + 1) }; }
  function ownerName(owner) { return ownerParts(owner).name; }
  function colorFor(owner) { const parts = ownerParts(owner); const ownColor = parts.name === nickname ? currentUserColor() : ""; return /^#[0-9a-f]{6}$/i.test(ownColor) ? ownColor : /^#[0-9a-f]{6}$/i.test(parts.color) ? parts.color : defaultColorFor(parts.name); }
  const guestColorKey = `rustpad:guest-color:${adapter.access.kind}:${adapter.access.key}`;
  function readGuestColor() { return sessionStorage.getItem(guestColorKey) || ""; }
  function writeGuestColor(color) { if (color) sessionStorage.setItem(guestColorKey, color); else sessionStorage.removeItem(guestColorKey); }
  function globalUserColor() { return globalColor || ""; }
  function noteUserColor() { return noteColor || ""; }
  function currentUserColor() { return noteUserColor() || globalUserColor(); }
  function currentOwner() { const color = currentUserColor(); return color ? `${nickname}\u001f${color}` : nickname; }
  function adoptCurrentOwnerAliases(model, contentLength) {
    const color = currentUserColor();
    if (!getAuthToken() || !/^#[0-9a-f]{6}$/i.test(color)) return model;
    const replacement = currentOwner();
    return replaceAuthorshipOwner(model, owner => {
      const parts = ownerParts(owner);
      return /^#[0-9a-f]{6}$/i.test(parts.color) && parts.color.toLowerCase() === color.toLowerCase();
    }, replacement, contentLength);
  }
  function updateCurrentUser() { const color = currentUserColor() || defaultColorFor(nickname); const pickerColor = /^#[0-9a-f]{6}$/i.test(color) ? color : "#7c6cff"; const overridden = Boolean(noteUserColor()); currentUser.querySelector(".user-chip__name").textContent = nickname; currentUser.style.setProperty("--owner", color); currentUser.title = overridden ? "Note color override" : "Global profile color"; userColorPicker.value = pickerColor; if (mobileColorPicker) mobileColorPicker.value = pickerColor; useGlobalColorButton.hidden = !overridden; document.querySelector(".mobile-editor-bubble")?.style.setProperty("--owner", color); }
  function sessionHeaders() {
    return accessToken && accessToken !== "cookie"
      ? { Authorization: `Bearer ${accessToken}` }
      : {};
  }
  function accountHeaders() { return {}; }
  function favoriteParams() {
    const target = adapter.favorite;
    if (!target) return "";
    const params = new URLSearchParams({ kind: target.kind, slug: target.slug });
    if (target.workspace_slug) params.set("workspace_slug", target.workspace_slug);
    return params.toString();
  }
  function renderFavoriteButton(active) {
    if (!favoriteToggle) return;
    const favorite = Boolean(active);
    favoriteToggle.hidden = !accountSession || !adapter.favorite;
    favoriteToggle.setAttribute("aria-pressed", String(favorite));
    favoriteToggle.querySelector("span").textContent = favorite ? "★" : "☆";
    const label = favorite
      ? t("favorites.remove", {}, "Remove from favorites")
      : t("favorites.add", {}, "Add to favorites");
    favoriteToggle.title = label;
    favoriteToggle.setAttribute("aria-label", label);
  }
  async function syncFavoriteButton() {
    if (!favoriteToggle || !adapter.favorite || !accountSession) {
      renderFavoriteButton(false);
      return;
    }
    try {
      const status = await api(`/api/auth/favorites/status?${favoriteParams()}`);
      renderFavoriteButton(Boolean(status.favorite));
    } catch (error) {
      if (error.status === 401 || error.status === 403 || error.status === 404) {
        favoriteToggle.hidden = true;
        return;
      }
      renderFavoriteButton(false);
    }
  }
  const mentionAutocomplete = createMentionAutocomplete(editor);
  const mentionNavigator = createMentionNavigator({
    container: document.querySelector("#mentioned-users"),
    list: document.querySelector("#mentioned-users-list"),
    previewContainer: document.querySelector("#mentioned-users-preview"),
    previewList: document.querySelector("#mentioned-users-preview-list"),
    editor, preview, getView: () => activeView(), onEditorScroll: () => syncEditorLayers(),
  });
  let mentionLoadId = 0;
  async function refreshMentionUsers() {
    const requestId = ++mentionLoadId;
    setMarkdownMentions([]);
    mentionAutocomplete.setUsers([]);
    mentionNavigator.setUsers([]);

    if (!accountSession || !info) { render(); return; }
    try {
      const params = new URLSearchParams({ kind: adapter.access.kind, slug: adapter.access.key });
      const response = await api(`/api/auth/resources/mentions?${params}`);
      if (requestId !== mentionLoadId) return;
      setMarkdownMentions(response.users || []);
      mentionAutocomplete.setUsers(response.users || []);
      mentionNavigator.setUsers(response.users || []);
    } catch {
      if (requestId !== mentionLoadId) return;
      setMarkdownMentions([]);
      mentionAutocomplete.setUsers([]);
      mentionNavigator.setUsers([]);
    }
    render();
  }

  function syncInlineTitleRename() {
    if (!documentTitle) return;
    const enabled = Boolean(adapter.renameTitle && info?.can_rename);
    documentTitle.classList.toggle("document-title--renamable", enabled);
    documentTitle.closest("#document-link-copy")?.classList.toggle("document-heading--has-renamable-title", enabled);
    if (enabled) documentTitle.title = t("editor.renameHint", {}, "Double-click to rename");
    else documentTitle.removeAttribute("title");
  }

  function beginInlineTitleRename() {
    if (!documentTitle || !adapter.renameTitle || !info?.can_rename || documentTitle.querySelector("input")) return;
    const previous = String(info.title || documentTitle.textContent || "").trim();
    const input = document.createElement("input");
    input.className = "document-title-inline-input";
    input.type = "text";
    input.maxLength = 80;
    input.value = previous;
    input.setAttribute("aria-label", t("editor.renameLabel", {}, "Note name"));
    documentTitle.replaceChildren(input);
    documentTitle.classList.add("document-title--editing");
    let finished = false;

    const restore = title => {
      documentTitle.classList.remove("document-title--editing");
      documentTitle.textContent = title;
      syncInlineTitleRename();
    };
    const finish = async save => {
      if (finished) return;
      finished = true;
      const next = input.value.trim();
      if (!save) { restore(previous); return; }
      if (!next) {
        restore(previous);
        return;
      }
      if (next === previous) { restore(previous); return; }
      input.disabled = true;
      try {
        const result = await adapter.renameTitle(sessionHeaders(), next);
        info = { ...info, title: result.title || next, updated_at: result.updated_at || info.updated_at };
        restore(info.title);
        document.title = adapter.title(info);
        toast.success(
          t("editor.renamed", { title: info.title }, `Renamed to “${info.title}”.`),
          { title: t("editor.renamedTitle", {}, "Note renamed") },
        );
      } catch (error) {
        restore(previous);
        toast.danger(error.message, { title: t("editor.renameFailed", {}, "Could not rename note") });
      }
    };

    input.addEventListener("keydown", event => {
      if (event.key === "Enter") {
        event.preventDefault();
        event.stopPropagation();
        void finish(true);
      } else if (event.key === "Escape") {
        event.preventDefault();
        event.stopPropagation();
        void finish(false);
      }
    });
    input.addEventListener("blur", () => { void finish(true); }, { once: true });
    input.focus();
    input.select();
  }

  documentTitle?.addEventListener("click", event => {
    if (!info?.can_rename) return;
    event.stopPropagation();
  });
  documentTitle?.addEventListener("dblclick", event => {
    if (!info?.can_rename) return;
    event.preventDefault();
    event.stopPropagation();
    beginInlineTitleRename();
  });

  async function loadNoteInfo() {
    info = await adapter.loadInfo(sessionHeaders());
    if (documentTitle && info.title) {
      documentTitle.removeAttribute("data-i18n");
      documentTitle.textContent = info.title;
    }
    syncInlineTitleRename();
    globalColor = info.global_color || ""; noteColor = info.note_color || "";
    if (!getAuthToken()) noteColor = readGuestColor();
    updateMarkdownFiles(info.files || []);
    void refreshMentionUsers();
    if (info.personal_editor_settings) {
      compactToggle.checked = info.compact_view !== false;
      lineToggle.checked = info.editor_line_numbers !== false;
      previewLineToggle.checked = info.preview_line_numbers === true;
      lineLinksToggle.checked = info.line_links === true;
      toolbarCollapsed = info.toolbar_collapsed === true;
      navbarCollapsed = info.navbar_collapsed === true;
      if (["mono", "system", "serif", "arial", "georgia"].includes(info.font_family)) fontFamily.value = info.font_family;
      if (["14", "16", "18", "20", "22"].includes(String(info.font_size))) fontSize.value = String(info.font_size);
    }
    authorshipMode = info.authorship_mode === "full" ? "full" : "simple";
    authorshipColorsEnabled = info.colors_enabled !== false;
    wrapEnabled = info.wrap_enabled === true;
    updateAuthorshipControls();
    syncMobileEditorControls();
    updateCurrentUser(); return info;
  }

  // Details are available only after access is granted, so this also runs after unlocking.
  function applyNoteInfo() {
    if (info.title) document.title = adapter.title(info);
    publicPageEnabled.checked = Boolean(info.public_page_enabled); publicTaskUpdates.checked = Boolean(info.allow_public_task_updates); unprotectPublicPage.checked = Boolean(info.public_page_unprotected); updatePageControls();
    adapter.configureView?.(info);
  }

  function updatePresence(users) {
    const entries = Array.isArray(users) ? users : [];
    presenceUsers = entries.map(entry => typeof entry === "string" ? { name: entry, color: "" } : entry || {});
    roomCount.textContent = t(entries.length === 1 ? "editor.user" : "editor.users", { count: entries.length }, `${entries.length} ${entries.length === 1 ? "user" : "users"}`);
    const existing = new Map();
    for (const li of roomUsers.children) {
      if (li.dataset.presenceName === undefined) continue;
      const bucket = existing.get(li.dataset.presenceName) || [];
      bucket.push(li);
      existing.set(li.dataset.presenceName, bucket);
    }
    const nodes = presenceUsers.map(user => {
      const name = String(user.name || "");
      const bucket = existing.get(name);
      const li = bucket?.shift() || document.createElement("li");
      const color = /^#[0-9a-f]{6}$/i.test(user.color || "") ? user.color : defaultColorFor(name);
      const displayName = name || t("editor.guest", {}, "Guest");
      if (!li.classList.contains("room-user")) {
        li.className = "room-user";
        li.append(document.createElement("span"), document.createElement("span"));
        li.firstElementChild.className = "room-user__dot";
      }
      li.dataset.presenceName = name;
      if (li.firstElementChild.style.getPropertyValue("--owner") !== color) li.firstElementChild.style.setProperty("--owner", color);
      if (li.lastElementChild.textContent !== displayName) li.lastElementChild.textContent = displayName;
      if (li.title !== displayName) li.title = displayName;
      return li;
    });
    if (!nodes.length) {
      const empty = document.createElement("li");
      empty.textContent = t("editor.noActiveUsers", {}, "No active users");
      nodes.push(empty);
    }
    reconcileChildren(roomUsers, nodes);
    renderParticipantBadges(authorshipColorsEnabled ? renderedAuthorshipOwners : []);
  }
  function updateLatency(ms) {
    const text = Number.isFinite(ms) ? `${ms} ms` : "— ms";
    socketLatency.textContent = text;
    const mobileLatency = document.querySelector("#mobile-socket-latency");
    if (mobileLatency) mobileLatency.textContent = text;
  }
  function setDiagnosticField(name, value) {
    document.querySelectorAll(`[data-connection-diagnostic="${name}"]`).forEach(node => { node.textContent = value; });
  }
  function formatDiagnosticDuration(milliseconds) {
    const seconds = Math.max(0, Math.floor(Number(milliseconds || 0) / 1000));
    if (seconds < 60) return `${seconds}s`;
    const minutes = Math.floor(seconds / 60);
    if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
    const hours = Math.floor(minutes / 60);
    return `${hours}h ${minutes % 60}m`;
  }
  function renderConnectionDiagnostics(snapshot = {}) {
    const server = snapshot.server || {};
    const runtime = snapshot.runtime || {};
    const latency = runtime.latency || {};
    const client = server.client || {};
    const quality = latency.quality || (runtime.state === "open" ? "measuring" : runtime.state || "waiting");
    const fallbackQuality = quality.charAt(0).toUpperCase() + quality.slice(1);
    const qualityLabel = t(`diagnostics.quality.${quality}`, {}, t(`diagnostics.state.${quality}`, {}, fallbackQuality));
    setDiagnosticField("quality", qualityLabel);
    setDiagnosticField("latency", Number.isFinite(latency.current)
      ? t("diagnostics.latency", {
        current: formatNumber(latency.current),
        average: formatNumber(latency.average),
        minimum: formatNumber(latency.minimum),
        maximum: formatNumber(latency.maximum),
      }, `${latency.current} ms · avg ${latency.average} ms · ${latency.minimum}–${latency.maximum} ms`)
      : t("diagnostics.waitHeartbeat", {}, "Waiting for heartbeat"));
    setDiagnosticField("jitter", Number.isFinite(latency.jitter) ? `${formatNumber(latency.jitter)} ms` : "—");
    setDiagnosticField("uptime", runtime.authenticated_at
      ? formatDiagnosticDuration(runtime.uptime_ms)
      : runtime.last_connection_uptime_ms
        ? t("diagnostics.lastUptime", { duration: formatDiagnosticDuration(runtime.last_connection_uptime_ms) }, `last ${formatDiagnosticDuration(runtime.last_connection_uptime_ms)}`)
        : "—");
    setDiagnosticField("reconnects", runtime.reconnect_attempt
      ? t("diagnostics.reconnectAttempt", { count: formatNumber(runtime.total_reconnects || 0), attempt: formatNumber(runtime.reconnect_attempt) }, `${runtime.total_reconnects || 0} · attempt ${runtime.reconnect_attempt}`)
      : formatNumber(runtime.total_reconnects || 0));
    const clientParts = [client.platform, client.timezone, client.language || client.accept_language, client.id ? `id ${client.id}` : null, client.user_agent];
    setDiagnosticField("client", clientParts.filter(Boolean).join(" · ") || t("diagnostics.waitServer", {}, "Waiting for server data"));
    let lastEvent;
    if (runtime.last_close) {
      const reason = runtime.last_close.reason ? translateSource(runtime.last_close.reason) : "";
      lastEvent = reason
        ? t("diagnostics.closedReason", { code: runtime.last_close.code, reason }, `Closed ${runtime.last_close.code}: ${reason}`)
        : t("diagnostics.closed", { code: runtime.last_close.code }, `Closed ${runtime.last_close.code}`);
    } else if (runtime.last_message_at) {
      const time = formatTime(runtime.last_message_at);
      lastEvent = t("diagnostics.messageAt", { time }, `Message ${time}`);
    } else {
      lastEvent = t("editor.noMessages", {}, "No messages yet");
    }
    const traffic = t("diagnostics.traffic", { received: formatBytes(runtime.bytes_received), sent: formatBytes(runtime.bytes_sent) }, `${formatBytes(runtime.bytes_received)} received · ${formatBytes(runtime.bytes_sent)} sent`);
    const buffered = runtime.buffered_amount
      ? t("diagnostics.buffered", { amount: formatBytes(runtime.buffered_amount) }, ` · ${formatBytes(runtime.buffered_amount)} buffered`)
      : "";
    const visibility = String(runtime.visibility || document.visibilityState || "visible");
    const visibilityLabel = t(`diagnostics.visibility.${visibility}`, {}, visibility);
    setDiagnosticField("last-event", `${lastEvent} · ${visibilityLabel} · ${traffic}${buffered}`);
    for (const details of [document.querySelector("#connection-details"), document.querySelector("#mobile-connection-details")]) {
      if (!details) continue;
      details.classList.remove("is-quality-excellent", "is-quality-good", "is-quality-degraded", "is-quality-poor");
      if (["excellent", "good", "degraded", "poor"].includes(quality)) details.classList.add(`is-quality-${quality}`);
    }
  }

  function appendLinkifiedText(container, value) { const text = String(value || ""); const urlPattern = /https?:\/\/[^\s<>{}\[\]"'`]+/gi; let index = 0; for (const match of text.matchAll(urlPattern)) { const start = match.index ?? 0; if (start > index) container.append(document.createTextNode(text.slice(index, start))); let raw = match[0], trail = ""; while (/[),.!?:;]$/.test(raw)) { trail = raw.slice(-1) + trail; raw = raw.slice(0, -1); } try { const url = new URL(raw); if (url.protocol === "http:" || url.protocol === "https:") { const link = document.createElement("a"); link.href = url.href; link.textContent = raw; link.target = "_blank"; link.rel = "noopener noreferrer"; container.append(link); } else container.append(document.createTextNode(raw)); } catch { container.append(document.createTextNode(raw)); } if (trail) container.append(document.createTextNode(trail)); index = start + match[0].length; } if (index < text.length) container.append(document.createTextNode(text.slice(index))); }
  function appendChatMessage(message) { const empty = chatMessages.querySelector(".chat-empty"); empty?.remove(); const row = document.createElement("p"); row.className = "chat-message"; const author = document.createElement("strong"); author.textContent = message.sender; const text = document.createElement("span"); appendLinkifiedText(text, message.text); row.append(author, text); chatMessages.append(row); while (chatMessages.children.length > 100) chatMessages.firstElementChild.remove(); chatMessages.scrollTop = chatMessages.scrollHeight; if (message.sender !== nickname && !roomDetails.open) { unreadChat++; chatUnread.hidden = false; chatUnread.textContent = unreadChat > 99 ? "99+" : String(unreadChat); if (mobileChatUnread) { mobileChatUnread.hidden = false; mobileChatUnread.textContent = chatUnread.textContent; } const oldTitle = document.title; if (!document.title.startsWith("● ")) document.title = `● ${oldTitle}`; if (document.hidden && Notification.permission === "granted") new Notification(t("editor.notificationChat", { sender: message.sender }, `${message.sender} wrote in RustPad`), { body: message.text.slice(0, 160), tag: "rustpad-room-chat" }); } }
  function clearUnread() { unreadChat = 0; chatUnread.hidden = true; chatUnread.textContent = ""; if (mobileChatUnread) { mobileChatUnread.hidden = true; mobileChatUnread.textContent = ""; } document.title = document.title.replace(/^● /, ""); }

  function setStatus(kind, text) { const className = `status__dot${kind ? ` is-${kind}` : ""}`; document.querySelector("#status-dot").className = className; document.querySelector("#status-text").textContent = text; const mobileDot = document.querySelector("#mobile-status-dot"); const mobileText = document.querySelector("#mobile-status-text"); if (mobileDot) mobileDot.className = className; if (mobileText) mobileText.textContent = text; }
  function showConnectionNotice(title, message, state = "reconnecting") {
    clearTimeout(connectionNoticeTimer);
    connectionNoticeTitle.textContent = title;
    connectionNoticeMessage.textContent = message;
    connectionNotice.hidden = false;
    connectionNotice.classList.remove("is-restored", "is-error", "is-reconnecting");
    connectionNotice.classList.add(`is-${state}`);
    requestAnimationFrame(() => connectionNotice.classList.add("is-visible"));
    if (state === "restored") connectionNoticeTimer = window.setTimeout(() => {
      connectionNotice.classList.remove("is-visible", "is-restored");
      connectionNoticeTimer = window.setTimeout(() => { connectionNotice.hidden = true; }, 220);
    }, 1800);
  }
  function hideConnectionNotice() {
    clearTimeout(connectionNoticeTimer);
    connectionNotice.classList.remove("is-visible", "is-restored", "is-error", "is-reconnecting");
    connectionNotice.hidden = true;
  }
  function handleSocketStatus(status, details = {}) {
    if (status === "online") {
      setStatus("online", t("status.connected", {}, "Connected"));
      if (connectionWasInterrupted || details.restored) showConnectionNotice(
        t("editor.connectionRestored", {}, "Connection restored"),
        t("editor.connectionRestored.message", {}, "Live editing is active again."),
        "restored",
      );
      connectionWasInterrupted = false;
      return;
    }
    if (status === "error") {
      connectionWasInterrupted = true;
      setStatus("error", t("status.connectionError", {}, "Connection error"));
      const message = details.persistent
        ? t("editor.connectionPersistent", {}, "The live connection is still unavailable. Automatic reconnect continues.")
        : translateSource(details.message || "The server connection was interrupted.");
      showConnectionNotice(t("editor.connectionError", {}, "Editor connection error"), message, "error");
      return;
    }
    if (status === "reconnecting") {
      connectionWasInterrupted = true;
      setStatus("reconnecting", t("status.reconnecting", {}, "Reconnecting..."));
      showConnectionNotice(
        t("editor.connectionInterrupted", {}, "Connection interrupted"),
        translateSource(details.message || t("editor.reconnectAuto", {}, "Trying to reconnect automatically.")),
        "reconnecting",
      );
      return;
    }
    setStatus("connecting", t("status.connecting", {}, "Connecting..."));
  }
  function updateAddressLabel() { document.querySelector(adapter.addressSelector).textContent = `${location.pathname}${location.search}`; }
  let mermaidRenderVersion = 0;
  async function renderMermaid() {
    const renderVersion = ++mermaidRenderVersion;
    updateInfrastructureResponsiveLayout(preview);
    const nodes = [...preview.querySelectorAll(".mermaid")];
    if (!nodes.length) return;
    preview.querySelectorAll(".mermaid-error").forEach(error => error.remove());
    try {
      nodes.forEach(node => {
        if (!node.dataset.mermaidSource) node.dataset.mermaidSource = node.textContent || "";
      });
      const mermaid = await loadMermaid();
      mermaid.initialize({ startOnLoad: false, theme: getTheme() === "dark" ? "dark" : "default", securityLevel: "strict" });
      await mermaid.run({ nodes });
      if (renderVersion === mermaidRenderVersion) {
        finalizeInfrastructureSvg(preview);
        preview.querySelectorAll(".mermaid-error").forEach(error => error.remove());
      }
    } catch {
      if (renderVersion !== mermaidRenderVersion) return;
      nodes.forEach(node => {
        if (!node.isConnected || !preview.contains(node) || !node.parentNode) return;
        if (node.previousElementSibling?.classList.contains("mermaid-error")) return;
        const message = document.createElement("p");
        message.className = "error mermaid-error";
        message.textContent = t("public.mermaidFailed", {}, "Failed to load Mermaid.");
        node.parentNode.insertBefore(message, node);
      });
    }
  }
  preview.addEventListener("infrastructure:render", () => { void renderMermaid(); });
  preview.addEventListener("infrastructure:zoom-change", event => {
    if (uiState.mode !== "markdown" || !canEditDocument()) return;
    const source = editor.value;
    const updated = updateInfrastructureZoomDirective(source, event.detail?.sourceLine, event.detail?.zoom);
    if (updated === null || updated === source) return;
    const position = mapSelectionThroughEdit(source, updated, editor.selectionStart, editor.selectionEnd);
    const scrollTop = editor.scrollTop, scrollLeft = editor.scrollLeft;
    const direction = editor.selectionDirection;
    editor.value = updated;
    editor.setSelectionRange(position.start, position.end, direction);
    editor.scrollTop = scrollTop;
    editor.scrollLeft = scrollLeft;
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  });
  async function renderCodeHighlight() { const nodes = preview.querySelectorAll('pre code[class^="language-"]:not(.language-mermaid)'); if (!nodes.length) return; try { const hljs = await loadHighlight(); nodes.forEach(node => { const lines = node.querySelectorAll(".code-line"); if (!lines.length) { hljs.highlightElement(node); return; } const language = [...node.classList].find(name => name.startsWith("language-"))?.slice(9); lines.forEach(line => { try { line.innerHTML = hljs.highlight(line.textContent, { language, ignoreIllegals: true }).value; } catch { line.innerHTML = hljs.highlightAuto(line.textContent).value; } }); node.classList.add("hljs"); }); } catch { } }
  async function renderMediaPlayers() { const nodes = preview.querySelectorAll("[data-rustpad-player]"); if (!nodes.length) return; try { const { hydrateMediaPlayers } = await loadMediaPlayer(); hydrateMediaPlayers(preview); } catch { } }
  let renderedAuthorshipOwners = [];
  function renderParticipantBadges(owners) {
    if (!participantBadges) return;
    const people = new Map();
    for (const owner of owners) people.set(ownerName(owner), { name: ownerName(owner), compactName: "", color: colorFor(owner) });
    for (const user of presenceUsers) {
      const name = user.name || t("editor.guest", {}, "Guest");
      const color = /^#[0-9a-f]{6}$/i.test(user.color || "") ? user.color : defaultColorFor(name);
      people.set(name, { name, compactName: user.compact_name || name, color });
    }
    participantBadges.hidden = authorshipMode !== "simple" || people.size < 2;
    const compact = people.size > 4;
    const previous = new Map([...participantBadges.children].map(badge => [badge.dataset.personName, badge]));
    const nodes = [...people.values()].map(person => {
      const badge = previous.get(person.name) || document.createElement("span");
      const label = compact && person.compactName ? person.compactName : person.name;
      badge.className = "participant-badge";
      badge.dataset.personName = person.name;
      if (badge.style.getPropertyValue("--owner") !== person.color) badge.style.setProperty("--owner", person.color);
      if (badge.textContent !== label) badge.textContent = label;
      if (badge.title !== person.name) badge.title = person.name;
      return badge;
    });
    reconcileChildren(participantBadges, nodes);
  }
  function syncOwnerLabels() {
    const canvas = ownerLabels.firstElementChild;
    if (canvas?.classList.contains("owner-labels-canvas")) {
      canvas.style.transform = `translate3d(0, ${-editor.scrollTop}px, 0)`;
    }
  }

  function syncEditorLayers() {
    virtualLayers.sync();
    gutter.scrollTop = editor.scrollTop;
    syncAuthorshipLayer(authorshipLayer, editor);
    syncOwnerLabels();
  }

  let gutterLineCount = 0;
  let gutterLineHeight = 0;
  let highlightedGutterLine = null;
  let visualLineTops = null;
  const wrapLayout = createEditorWrapLayout(editor);
  let lastMeasuredEditorWidth = editor.clientWidth;
  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(() => {
      const width = editor.clientWidth;
      if (!wrapEnabled || width === lastMeasuredEditorWidth || width < 1) return;
      lastMeasuredEditorWidth = width;
      requestAnimationFrame(() => renderGutter());
    }).observe(editor);
  }
  document.fonts?.addEventListener?.("loadingdone", () => {
    if (wrapEnabled) { wrapLayout.invalidate(); renderGutter(); }
  });
  function visualLineOffset(sourceLine) {
    return offsetAtSourceLine(wrapEnabled ? visualLineTops : null, sourceLine, editorLineHeight());
  }
  let cachedLineText = null, cachedLineStarts = [0];
  const virtualLayers = createVirtualEditorLayers({ editor, gutter, ownerLabels, authorshipLayer, colorFor, ownerName });
  function updateLinkedLineHighlight() {
    const lineCount = cachedLineText === editor.value
      ? cachedLineStarts.length : Math.max(1, (editor.value.match(/\n/g) || []).length + 1);
    const linkedLine = lineFromHash(location.hash, lineCount);
    if (virtualLayers.active) virtualLayers.highlight(linkedLine);
    else {
      gutter.querySelector(`[data-line="${highlightedGutterLine}"]`)?.classList.remove("is-linked");
      gutter.querySelector(`[data-line="${linkedLine}"]`)?.classList.add("is-linked");
    }
    highlightedGutterLine = linkedLine;
  }
  function renderGutter() {
    document.body.classList.toggle("hide-editor-line-numbers", !lineToggle.checked);
    document.body.classList.toggle("hide-preview-line-numbers", !previewLineToggle.checked);
    document.body.classList.toggle("line-links-enabled", lineLinksToggle.checked);
    gutter.setAttribute("aria-hidden", String(!lineLinksToggle.checked));

    const content = editor.value;
    cachedLineText = content;
    cachedLineStarts = buildLineStarts(content);
    const lineCount = cachedLineStarts.length;
    const owners = authorshipOwners(authorship);
    renderedAuthorshipOwners = owners;
    const showAuthorship = authorshipColorsEnabled && owners.length > 0;
    const full = authorshipMode === "full";
    const authorsByLine = showAuthorship && full ? lineAuthors(content, authorship) : [];
    authorshipLayer.hidden = !showAuthorship;
    ownerLabels.hidden = !full || !showAuthorship;
    renderParticipantBadges(authorshipColorsEnabled ? owners : []);
    document.querySelectorAll("[data-authorship-mode]").forEach(button => button.classList.toggle("active", button.dataset.authorshipMode === authorshipMode));
    editorWorkspace.dataset.authorshipMode = authorshipMode;
    const style = getComputedStyle(editor), lineHeight = parseFloat(style.lineHeight) || 29, fontSize = parseFloat(style.fontSize) || 14, paddingTop = parseFloat(style.paddingTop) || 24, paddingBottom = parseFloat(style.paddingBottom) || 24;
    visualLineTops = wrapEnabled ? wrapLayout.measure(content, cachedLineStarts, style, lineHeight) : null;
    gutter.style.paddingTop = `${paddingTop}px`; gutter.style.paddingBottom = `${paddingBottom}px`; gutter.style.lineHeight = `${lineHeight}px`;
    ownerLabels.style.setProperty("--editor-line-height", `${lineHeight}px`);
    ownerLabels.style.setProperty("--editor-rendered-font-size", `${fontSize}px`);
    if (lineCount >= VIRTUAL_LINE_THRESHOLD) {
      if (!virtualLayers.active) gutterLineCount = 0;
      virtualLayers.update({
        content, lineStarts: cachedLineStarts, model: authorship, authorsByLine,
        full, visible: showAuthorship, link: lineFromHash(location.hash, lineCount),
        computedStyle: style, lineTops: visualLineTops,
      });
      updateLinkedLineHighlight();
      syncEditorLayers();
      return;
    }
    if (virtualLayers.active) {
      virtualLayers.destroy();
      gutterLineCount = 0;
      gutterLineHeight = 0;
      highlightedGutterLine = null;
    }
    const lines = Array.from({ length: lineCount });
    if (gutterLineHeight !== lineHeight && !visualLineTops) {
      for (const row of gutter.children) row.style.height = `${lineHeight}px`;
    }
    gutterLineHeight = lineHeight;
    if (lineCount > gutterLineCount) {
      let html = "";
      for (let i = gutterLineCount; i < lineCount; i++) {
        html += `<div class="line-number-row" style="height:${lineHeight}px"><button class="line-number-button" type="button" tabindex="-1" data-line="${i + 1}" aria-label="Copy link to line ${i + 1}">${i + 1}</button></div>`;
      }
      gutter.insertAdjacentHTML("beforeend", html);
    } else if (lineCount < gutterLineCount) {
      for (let i = gutterLineCount; i > lineCount; i--) gutter.lastElementChild?.remove();
    }
    gutterLineCount = lineCount;
    if (visualLineTops) {
      for (let i = 0; i < lineCount; i++) {
        const row = gutter.children[i];
        const height = visualLineTops[i + 1] - visualLineTops[i];
        if (row && row.style.height !== `${height}px`) row.style.height = `${height}px`;
      }
    } else {
      for (const row of gutter.children) if (row.style.height !== `${lineHeight}px`) row.style.height = `${lineHeight}px`;
    }
    if (full) {
      let previousAuthorSignature = null;
      ownerLabels.innerHTML = `<div class="owner-labels-canvas">${lines.map((_, i) => {
        const authors = authorsByLine[i] || [];
        if (!authors.length) return "";
        const top = paddingTop + (visualLineTops?.[i] ?? i * lineHeight) + lineHeight / 2;
        const signature = authors.map(owner => ownerName(owner)).sort((a, b) => a.localeCompare(b)).join("\u0000");
        if (signature === previousAuthorSignature) return "";
        previousAuthorSignature = signature;
        const badges = authors.map(owner => `<span class="owner-label" style="--owner:${colorFor(owner)}">${escapeHtml(ownerName(owner))}</span>`).join("");
        return `<span class="owner-label-group" style="top:${top}px">${badges}</span>`;
      }).join("")}</div>`;
    } else ownerLabels.replaceChildren();
    if (showAuthorship) renderAuthorshipLayer(authorshipLayer, editor, authorship, colorFor);
    else authorshipLayer.replaceChildren();
    updateLinkedLineHighlight();
    syncEditorLayers();
  }

  function revealHeadingAnchor() {
    if (!location.hash || location.hash === lastRevealedHeadingHash || uiState.mode !== "markdown") return;
    let id;
    try { id = decodeURIComponent(location.hash.slice(1)); } catch { return; }
    if (!id || /^L[1-9]\d*$/i.test(id)) return;
    const heading = [...preview.querySelectorAll("h1[id], h2[id], h3[id], h4[id], h5[id], h6[id]")]
      .find(element => element.id === id);
    if (!heading) return;
    for (let parent = heading.parentElement; parent && parent !== preview; parent = parent.parentElement) {
      if (parent.matches("details.markdown-details")) parent.open = true;
    }
    if (renderedView !== "edit") {
      const headingBounds = heading.getBoundingClientRect();
      const previewBounds = preview.getBoundingClientRect();
      preview.scrollTop += headingBounds.top - previewBounds.top - 16;
    }
    if (renderedView !== "preview") {
      const sourceLine = Number(heading.dataset.sourceLine);
      if (Number.isFinite(sourceLine)) scrollEditorToAnchor({ sourceLine });
    }
    lastRevealedHeadingHash = location.hash;
  }

  function revealLinkedLine() {
    if (!location.hash || location.hash === lastRevealedLineHash) return;
    const hasCurrentIndex = cachedLineText === editor.value;
    const lineCount = hasCurrentIndex ? cachedLineStarts.length
      : Math.max(1, (editor.value.match(/\n/g) || []).length + 1);
    const line = lineFromHash(location.hash, lineCount);
    if (!line) return;
    const offset = hasCurrentIndex ? cachedLineStarts[line - 1] : lineStartOffset(editor.value, line);
    if (offset == null) return;

    const style = getComputedStyle(editor);
    const lineHeight = parseFloat(style.lineHeight) || 29;
    const paddingTop = parseFloat(style.paddingTop) || 24;
    const lineTop = paddingTop + visualLineOffset(line);
    const lineBottom = lineTop + lineHeight;
    if (lineTop < editor.scrollTop || lineBottom > editor.scrollTop + editor.clientHeight) {
      editor.scrollTop = Math.max(0, lineTop - Math.max(lineHeight, editor.clientHeight * 0.25));
    }
    editor.setSelectionRange(offset, offset);
    lastRevealedLineHash = location.hash;
    gutter.querySelectorAll(".line-number-button.is-linked").forEach(button => button.classList.remove("is-linked"));
    gutter.querySelector(`[data-line="${line}"]`)?.classList.add("is-linked");
    syncEditorLayers();
  }
  function escapeHtml(v) { return String(v).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#039;" }[c])); } function formatDate(value) { const raw = String(value ?? "").trim(); let normalized = raw; if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?[+-]\d{2}$/.test(normalized)) normalized = normalized.replace(" ", "T") + ":00"; else if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?[+-]\d{2}:\d{2}$/.test(normalized)) normalized = normalized.replace(" ", "T"); else if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?$/.test(normalized)) normalized = normalized.replace(" ", "T") + "Z"; const date = new Date(normalized); return Number.isNaN(date.getTime()) ? raw : formatDateTime(date, { year: "numeric", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", second: "2-digit" }); }

  function previewNodeMarkdownParts(current) {
    if (current.nodeType !== Node.ELEMENT_NODE) return { open: "", close: "", atomic: null };
    const tag = current.tagName.toLowerCase();
    if (current.classList.contains("heading-permalink")) return { open: "", close: "", atomic: "" };
    if (tag === "strong" || tag === "b") return { open: "**", close: "**", atomic: null };
    if (tag === "em" || tag === "i") return { open: "*", close: "*", atomic: null };
    if (tag === "s" || tag === "del") return { open: "~~", close: "~~", atomic: null };
    if (tag === "mark") return { open: "==", close: "==", atomic: null };
    if (tag === "code") return { open: "`", close: "`", atomic: null };
    if (tag === "sub") return { open: "~", close: "~", atomic: null };
    if (tag === "sup" && !current.classList.contains("footnote-ref")) return { open: "^", close: "^", atomic: null };
    const fileAlias = current.getAttribute("data-file-alias");
    const fileName = current.getAttribute("data-file-name");
    if (tag === "span" && fileAlias === "image-container") {
      const alias = current.getAttribute("data-image-alias-source");
      if (alias) return { open: "", close: "", atomic: alias };
    }
    if (tag === "a" && fileAlias === "file" && fileName) return { open: `[file=${fileName},`, close: "]", atomic: null };
    if (tag === "a") return { open: "[", close: `](${current.getAttribute("href") || "#"})`, atomic: null };
    if (tag === "img") {
      const alt = current.getAttribute("alt") || "";
      if (fileAlias === "image" && fileName) {
        const safeAlt = alt.replace(/\]/g, ")").replace(/[\r\n]+/g, " ");
        return { open: "", close: "", atomic: `[image=${fileName},${safeAlt}]` };
      }
      const src = current.getAttribute("src") || "";
      const title = current.getAttribute("title");
      return { open: "", close: "", atomic: `![${alt}](${src}${title ? ` "${title.replace(/"/g, "&quot;")}"` : ""})` };
    }
    if (tag === "br") return { open: "", close: "", atomic: "\n" };
    return { open: "", close: "", atomic: null };
  }

  function previewNodeMarkdown(current) {
    if (current.nodeType === Node.TEXT_NODE) return (current.nodeValue || "").replace(/\u00a0/g, " ");
    if (current.nodeType !== Node.ELEMENT_NODE) return "";
    const parts = previewNodeMarkdownParts(current);
    if (parts.atomic !== null) return parts.atomic;
    const body = [...current.childNodes].map(previewNodeMarkdown).join("");
    return `${parts.open}${body}${parts.close}`;
  }

  function markdownFromPreview(node) {
    return [...node.childNodes].map(previewNodeMarkdown).join("");
  }

  function markdownPointOffset(root, container, offset) {
    let result = 0;
    let found = false;
    const contains = (parent, child) => parent === child || (parent.nodeType === Node.ELEMENT_NODE && parent.contains(child));
    const walk = (current, isRoot = false) => {
      if (found) return;
      if (current === container) {
        if (current.nodeType === Node.TEXT_NODE) result += Math.max(0, Math.min(offset, (current.nodeValue || "").length));
        else if (current.nodeType === Node.ELEMENT_NODE) {
          const parts = isRoot ? { open: "", close: "", atomic: null } : previewNodeMarkdownParts(current);
          if (parts.atomic !== null) result += offset > 0 ? parts.atomic.length : 0;
          else {
            result += parts.open.length;
            const children = [...current.childNodes];
            for (let index = 0; index < Math.min(offset, children.length); index++) result += previewNodeMarkdown(children[index]).length;
          }
        }
        found = true;
        return;
      }
      if (current.nodeType === Node.TEXT_NODE) {
        result += (current.nodeValue || "").length;
        return;
      }
      if (current.nodeType !== Node.ELEMENT_NODE) return;
      const parts = isRoot ? { open: "", close: "", atomic: null } : previewNodeMarkdownParts(current);
      if (parts.atomic !== null) {
        result += parts.atomic.length;
        return;
      }
      result += parts.open.length;
      for (const child of current.childNodes) {
        if (contains(child, container)) {
          walk(child);
          return;
        }
        result += previewNodeMarkdown(child).length;
      }
      result += parts.close.length;
    };
    walk(root, true);
    return found ? result : 0;
  }

  function previewCaretOffset(target) {
    const selection = window.getSelection();
    if (!selection?.rangeCount) return 0;
    const range = selection.getRangeAt(0);
    if (!target.contains(range.startContainer)) return 0;
    const prefix = range.cloneRange();
    prefix.selectNodeContents(target);
    prefix.setEnd(range.startContainer, range.startOffset);
    return prefix.toString().length;
  }
  function placePreviewCaret(target, offset) {
    const walker = document.createTreeWalker(target, NodeFilter.SHOW_TEXT);
    let remaining = Math.max(0, offset), node;
    while ((node = walker.nextNode())) {
      if (remaining <= node.nodeValue.length) {
        const range = document.createRange(); range.setStart(node, remaining); range.collapse(true);
        const selection = window.getSelection(); selection.removeAllRanges(); selection.addRange(range); return;
      }
      remaining -= node.nodeValue.length;
    }
    const range = document.createRange(); range.selectNodeContents(target); range.collapse(false);
    const selection = window.getSelection(); selection.removeAllRanges(); selection.addRange(range);
  }
  function deactivatePreviewEdit(target) {
    if (!target) return;
    target.removeAttribute("contenteditable");
    target.removeAttribute("spellcheck");
    target.classList.remove("preview-editable--active");
  }

  function activatePreviewEdit(target, offset = null) {
    if (!target || !canEditDocument()) return;
    const active = preview.querySelector('.preview-editable[contenteditable="true"]');
    if (active && active !== target) {
      const targetIndex = [...preview.querySelectorAll(".preview-editable")].indexOf(target);
      active.blur();
      target = preview.querySelectorAll(".preview-editable")[targetIndex];
      if (!target) return;
    }
    target.setAttribute("contenteditable", "true");
    target.setAttribute("spellcheck", "true");
    target.classList.add("preview-editable--active");
    target.focus({ preventScroll: true });
    placePreviewCaret(target, offset == null ? previewCaretOffset(target) : offset);
  }

  function movePreviewCaret(target, direction) {
    const editables = [...preview.querySelectorAll(".preview-editable")];
    const index = editables.indexOf(target);
    if (index < 0 || !editables[index + direction]) return false;
    const offset = previewCaretOffset(target);
    target.blur();
    const next = [...preview.querySelectorAll(".preview-editable")][index + direction];
    if (!next) return false;
    activatePreviewEdit(next, offset);
    next.scrollIntoView({ block: "nearest" });
    return true;
  }
  function continueIndentation(event) {
    if (event.key !== "Enter" || event.shiftKey || event.ctrlKey || event.metaKey || event.altKey) return;
    const start = editor.selectionStart, end = editor.selectionEnd;
    const lineStart = editor.value.lastIndexOf("\n", start - 1) + 1;
    const current = editor.value.slice(lineStart, start);
    const indent = (current.match(/^[ \t]*/) || [""])[0];
    if (!indent) return;
    event.preventDefault();
    editor.setRangeText(`\n${indent}`, start, end, "end");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }

  function formatBytes(bytes) { const value = Math.max(0, Number(bytes) || 0), units = ["B", "KB", "MB", "GB", "TB"]; let size = value, index = 0; while (size >= 1024 && index < units.length - 1) { size /= 1024; index++; } return `${formatNumber(index === 0 ? Math.round(size) : size, { maximumFractionDigits: index === 0 ? 0 : size >= 10 ? 1 : 2 })} ${units[index]}`; }

  function replaceTableCell(line, index, value) {
    const leading = line.trimStart().startsWith("|"), trailing = line.trimEnd().endsWith("|");
    let body = line.trim(); if (leading) body = body.slice(1); if (trailing) body = body.slice(0, -1);
    const cells = body.split("|").map(cell => cell.trim()); while (cells.length <= index) cells.push(""); cells[index] = value.replace(/\|/g, "&#124;");
    return `${leading ? "| " : ""}${cells.join(" | ")}${trailing ? " |" : ""}`;
  }
  function sourceLineBounds(lineIndex) {
    const lines = editor.value.split("\n");
    if (lineIndex < 0 || lineIndex >= lines.length) return null;
    let start = 0;
    for (let index = 0; index < lineIndex; index++) start += lines[index].length + 1;
    return { start, end: start + lines[lineIndex].length, text: lines[lineIndex], lineIndex };
  }

  function imageFramesForLine(lineNumber) {
    return [...preview.querySelectorAll(".markdown-alias-image")].filter(frame =>
      Number(frame.closest("[data-source-line]")?.dataset.sourceLine) === lineNumber
    );
  }

  function imageFramePosition(frame) {
    const lineNumber = Number(frame.closest("[data-source-line]")?.dataset.sourceLine);
    const aliasSource = frame.dataset.imageAliasSource || "";
    if (!Number.isInteger(lineNumber) || lineNumber < 1 || !aliasSource) return null;
    const frames = imageFramesForLine(lineNumber);
    const frameIndex = frames.indexOf(frame);
    if (frameIndex < 0) return null;
    const sourceOccurrence = frames.slice(0, frameIndex)
      .filter(item => item.dataset.imageAliasSource === aliasSource).length;
    return { lineNumber, frameIndex, aliasSource, sourceOccurrence };
  }

  function selectedImageFrame() {
    return preview.querySelector(".markdown-alias-image.is-selected");
  }

  function clearSelectedImageFrame() {
    const active = selectedImageFrame();
    if (!active) return;
    active.classList.remove("is-selected");
    active.querySelector(".image-alias-tools")?.remove();
    active.querySelector(".image-alias-resize")?.remove();
  }

  function imageFrameDimensions(frame) {
    const rect = frame.getBoundingClientRect();
    return {
      width: Math.max(1, Math.round(Number(frame.dataset.imageWidth) || rect.width)),
      height: Math.max(1, Math.round(Number(frame.dataset.imageHeight) || rect.height)),
    };
  }

  function imageFrameAspectRatio(frame) {
    const image = frame?.querySelector("img");
    if (image?.naturalWidth > 0 && image?.naturalHeight > 0) return image.naturalWidth / image.naturalHeight;
    const dimensions = imageFrameDimensions(frame);
    return Math.max(.01, dimensions.width / Math.max(1, dimensions.height));
  }

  function clampImageDimension(value) {
    const number = Math.round(Number(value));
    if (!Number.isFinite(number)) return null;
    return Math.max(1, Math.min(10000, number));
  }

  function syncImageSizeInput(frame, changedInput) {
    const tools = frame?.querySelector(".image-alias-tools");
    const lock = tools?.querySelector("[data-image-aspect-lock]");
    if (!tools || !lock?.checked || !(changedInput instanceof HTMLInputElement)) return;

    const widthInput = tools.querySelector("[data-image-width-input]");
    const heightInput = tools.querySelector("[data-image-height-input]");
    const ratio = imageFrameAspectRatio(frame);
    const changed = clampImageDimension(changedInput.value);
    if (!changed || !Number.isFinite(ratio) || ratio <= 0) return;

    if (changedInput === widthInput && heightInput) heightInput.value = String(clampImageDimension(changed / ratio));
    if (changedInput === heightInput && widthInput) widthInput.value = String(clampImageDimension(changed * ratio));
  }

  function previewImageFrameSize(frame, width, height) {
    frame.dataset.imageWidth = String(width);
    frame.dataset.imageHeight = String(height);
    frame.style.setProperty("--image-width", `${width}px`);
    frame.style.setProperty("--image-height", `${height}px`);
    frame.style.setProperty("--image-aspect", `${width} / ${height}`);
    const widthInput = frame.querySelector("[data-image-width-input]");
    const heightInput = frame.querySelector("[data-image-height-input]");
    if (widthInput) widthInput.value = String(width);
    if (heightInput) heightInput.value = String(height);
  }

  let keepImageAspectRatio = true;

  function positionImageTools(frame) {
    const tools = frame?.querySelector(".image-alias-tools");
    if (!tools || !frame?.isConnected) return;

    // Keep the floating toolbar completely inside the visual viewport.
    // Using fixed positioning prevents the toolbar itself from increasing the
    // document scroll width when the selected image is narrow or near an edge.
    const margin = 12;
    const viewport = window.visualViewport;
    const viewportLeft = viewport?.offsetLeft || 0;
    const viewportWidth = viewport?.width || document.documentElement.clientWidth || window.innerWidth;
    const availableWidth = Math.max(1, Math.floor(viewportWidth - margin * 2));
    const frameRect = frame.getBoundingClientRect();

    tools.style.position = "fixed";
    tools.style.maxWidth = `${availableWidth}px`;
    tools.style.left = `${viewportLeft + margin}px`;
    tools.style.top = `${Math.round(frameRect.top + 8)}px`;

    const toolsRect = tools.getBoundingClientRect();
    const minLeft = viewportLeft + margin;
    const maxLeft = viewportLeft + viewportWidth - margin - toolsRect.width;
    const preferredLeft = frameRect.left + Math.min(8, Math.max(0, frameRect.width - toolsRect.width) / 2);
    const clampedLeft = Math.max(minLeft, Math.min(Math.max(minLeft, maxLeft), preferredLeft));
    tools.style.left = `${Math.floor(clampedLeft)}px`;
  }

  function repositionSelectedImageTools() {
    const frame = selectedImageFrame();
    if (frame) positionImageTools(frame);
  }

  function selectImageFrame(frame) {
    if (!frame || !canEditDocument()) return;
    if (selectedImageFrame() === frame && frame.querySelector(".image-alias-tools")) return;
    clearSelectedImageFrame();
    frame.classList.add("is-selected");
    const dimensions = imageFrameDimensions(frame);
    const explicitAlignment = frame.dataset.imageAlign || "";
    const tools = document.createElement("div");
    tools.className = "image-alias-tools";
    tools.setAttribute("role", "toolbar");
    tools.setAttribute("aria-label", t("files.imageLayout", {}, "Image layout"));
    tools.innerHTML = `<div class="image-alias-align" role="group" aria-label="${escapeHtml(t("files.imageAlignment", {}, "Image alignment"))}">
      <button type="button" data-image-align=""${explicitAlignment ? "" : ' class="active"'}>${escapeHtml(t("editor.layout.auto", {}, "Auto"))}</button>
      <button type="button" data-image-align="left"${explicitAlignment === "left" ? ' class="active"' : ""}>${escapeHtml(t("editor.layout.left", {}, "Left"))}</button>
      <button type="button" data-image-align="center"${explicitAlignment === "center" ? ' class="active"' : ""}>${escapeHtml(t("editor.layout.center", {}, "Center"))}</button>
      <button type="button" data-image-align="right"${explicitAlignment === "right" ? ' class="active"' : ""}>${escapeHtml(t("editor.layout.right", {}, "Right"))}</button>
    </div><div class="image-alias-size">
      <label>W<input type="number" min="1" max="10000" step="1" value="${dimensions.width}" data-image-width-input aria-label="${escapeHtml(t("files.imageWidth", {}, "Image width"))}"></label>
      <span aria-hidden="true">×</span>
      <label>H<input type="number" min="1" max="10000" step="1" value="${dimensions.height}" data-image-height-input aria-label="${escapeHtml(t("files.imageHeight", {}, "Image height"))}"></label>
      <label class="image-alias-aspect"><input type="checkbox" data-image-aspect-lock${keepImageAspectRatio ? " checked" : ""}>${escapeHtml(t("editor.keepAspectRatio", {}, "Keep proportions"))}</label>
      <button type="button" data-image-size-apply>${escapeHtml(t("common.set", {}, "Set"))}</button>
      <button type="button" data-image-size-reset>${escapeHtml(t("editor.layout.natural", {}, "Natural"))}</button>
    </div>`;
    const resize = document.createElement("button");
    resize.type = "button";
    resize.className = "image-alias-resize";
    resize.setAttribute("aria-label", t("editor.resizeImage", {}, "Resize image"));
    resize.title = t("editor.dragResize", {}, "Drag to resize");
    frame.append(tools, resize);
    requestAnimationFrame(() => positionImageTools(frame));
  }

  function updateImageFrameAlias(frame, patch) {
    if (!canEditDocument()) return false;
    const position = imageFramePosition(frame);
    if (!position) return false;
    const bounds = sourceLineBounds(position.lineNumber - 1);
    if (!bounds) return false;
    const nextLine = updateImageAliasInLineBySource(
      bounds.text,
      position.aliasSource,
      position.sourceOccurrence,
      patch,
    );
    if (nextLine == null || nextLine === bounds.text) return false;
    editor.setRangeText(nextLine, bounds.start, bounds.end, "preserve");
    editor.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "insertReplacementText" }));
    requestAnimationFrame(() => selectImageFrame(imageFramesForLine(position.lineNumber)[position.frameIndex]));
    return true;
  }

  function applyImageSizeFromTools(frame) {
    const tools = frame.querySelector(".image-alias-tools");
    const width = Math.round(Number(tools?.querySelector("[data-image-width-input]")?.value));
    const height = Math.round(Number(tools?.querySelector("[data-image-height-input]")?.value));
    if (!Number.isFinite(width) || !Number.isFinite(height) || width < 1 || height < 1 || width > 10000 || height > 10000) {
      toast.warning("Enter a width and height between 1 and 10,000 px.", { title: "Invalid image size" });
      return;
    }
    updateImageFrameAlias(frame, { width, height });
  }

  function startImageResize(event, frame) {
    if (!canEditDocument()) return;
    const handle = event.target.closest(".image-alias-resize");
    if (!handle) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const rect = frame.getBoundingClientRect();
    const ratio = imageFrameAspectRatio(frame);
    const keepAspectRatio = frame.querySelector("[data-image-aspect-lock]")?.checked !== false;
    const parentWidth = frame.parentElement?.getBoundingClientRect().width || preview.clientWidth;
    const maxWidth = Math.max(1, Math.min(10000, Math.round(parentWidth)));
    const minWidth = Math.min(80, maxWidth);
    const startX = event.clientX;
    const startY = event.clientY;
    const startWidth = Math.max(minWidth, Math.round(rect.width));
    const startHeight = Math.max(1, Math.round(rect.height));
    let width = startWidth;
    let height = startHeight;

    handle.setPointerCapture(event.pointerId);
    frame.classList.add("is-resizing", "markdown-alias-image--sized");
    const move = moveEvent => {
      width = Math.max(minWidth, Math.min(maxWidth, Math.round(startWidth + moveEvent.clientX - startX)));
      height = keepAspectRatio
        ? Math.max(1, Math.min(10000, Math.round(width / ratio)))
        : Math.max(1, Math.min(10000, Math.round(startHeight + moveEvent.clientY - startY)));
      previewImageFrameSize(frame, width, height);
    };
    const finish = () => {
      frame.classList.remove("is-resizing");
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", finish);
      handle.removeEventListener("pointercancel", finish);
      updateImageFrameAlias(frame, { width, height });
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", finish);
    handle.addEventListener("pointercancel", finish);
  }

  function tableCellBounds(line, cellIndex) {
    const first = line.search(/\S|$/);
    const trailingWhitespace = (line.match(/\s*$/) || [""])[0].length;
    let bodyStart = first;
    let bodyEnd = line.length - trailingWhitespace;
    if (line[bodyStart] === "|") bodyStart++;
    if (bodyEnd > bodyStart && line[bodyEnd - 1] === "|") bodyEnd--;
    const body = line.slice(bodyStart, bodyEnd);
    const segments = [];
    let segmentStart = 0;
    for (let index = 0; index <= body.length; index++) {
      if (index === body.length || body[index] === "|") {
        const raw = body.slice(segmentStart, index);
        const left = (raw.match(/^\s*/) || [""])[0].length;
        const right = (raw.match(/\s*$/) || [""])[0].length;
        segments.push({ start: bodyStart + segmentStart + left, end: bodyStart + index - right });
        segmentStart = index + 1;
      }
    }
    return segments[cellIndex] || { start: bodyStart, end: bodyStart };
  }

  function editableSourceBounds(target) {
    const lineIndex = Number(target?.dataset.sourceLine) - 1;
    const line = sourceLineBounds(lineIndex);
    if (!line) return null;
    if (target.dataset.tableCell !== undefined) {
      const cell = tableCellBounds(line.text, Number(target.dataset.tableCell));
      return { start: line.start + cell.start, end: line.start + cell.end, line };
    }
    const prefix = target.dataset.rawSourceEdit === "true" ? "" : (target.dataset.sourcePrefix || "");
    const suffix = target.dataset.rawSourceEdit === "true" ? "" : (target.dataset.sourceSuffix || "");
    return {
      start: Math.min(line.end, line.start + prefix.length),
      end: Math.max(line.start, line.end - suffix.length),
      line,
    };
  }

  function editableAtBoundary(container, offset, preferPrevious = false) {
    const element = container.nodeType === Node.ELEMENT_NODE ? container : container.parentElement;
    const direct = element?.closest?.(".preview-editable");
    if (direct && preview.contains(direct)) return direct;
    if (container.nodeType !== Node.ELEMENT_NODE) return null;
    const children = [...container.childNodes];
    const candidate = preferPrevious ? children[Math.max(0, offset - 1)] : children[Math.min(offset, children.length - 1)];
    const candidates = candidate ? [candidate] : [];
    for (const node of candidates) {
      const candidateElement = node.nodeType === Node.ELEMENT_NODE ? node : node.parentElement;
      if (candidateElement?.matches?.(".preview-editable")) return candidateElement;
      const nested = candidateElement?.querySelectorAll?.(".preview-editable");
      if (nested?.length) return preferPrevious ? nested[nested.length - 1] : nested[0];
    }
    const source = element?.closest?.(".preview-source-line");
    const nested = source?.querySelectorAll?.(".preview-editable");
    return nested?.length ? (preferPrevious ? nested[nested.length - 1] : nested[0]) : null;
  }

  function previewPointSourceOffset(container, offset, preferPrevious = false) {
    const target = editableAtBoundary(container, offset, preferPrevious);
    const bounds = editableSourceBounds(target);
    if (!target || !bounds) return null;
    let bodyOffset;
    if (target === container || target.contains(container)) bodyOffset = markdownPointOffset(target, container, offset);
    else bodyOffset = preferPrevious ? bounds.end - bounds.start : 0;
    return {
      offset: Math.max(bounds.start, Math.min(bounds.end, bounds.start + bodyOffset)),
      target,
      bounds,
    };
  }

  function previewSelectionSourceRange({ expandWholeLines = false } = {}) {
    const selection = window.getSelection();
    if (!selection?.rangeCount || selection.isCollapsed) return null;
    const range = selection.getRangeAt(0);
    const startInside = range.startContainer === preview || preview.contains(range.startContainer);
    const endInside = range.endContainer === preview || preview.contains(range.endContainer);
    if (!startInside || !endInside) return null;
    const startPoint = previewPointSourceOffset(range.startContainer, range.startOffset, false);
    const endPoint = previewPointSourceOffset(range.endContainer, range.endOffset, true);
    if (!startPoint || !endPoint) return null;
    let start = Math.min(startPoint.offset, endPoint.offset);
    let end = Math.max(startPoint.offset, endPoint.offset);
    if (expandWholeLines && startPoint.bounds.line.lineIndex !== endPoint.bounds.line.lineIndex) {
      if (start === startPoint.bounds.start) start = startPoint.bounds.line.start;
      if (end === endPoint.bounds.end) {
        end = endPoint.bounds.line.end;
        if (end < editor.value.length && editor.value[end] === "\n") end++;
      }
    }
    return { start, end };
  }

  function deletePreviewSelection() {
    if (!canEditDocument()) return false;
    const range = previewSelectionSourceRange({ expandWholeLines: true });
    if (!range || range.end <= range.start) return false;
    editor.setRangeText("", range.start, range.end, "end");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
    return true;
  }

  function previewShortcutFormat(event) {
    const primary = event.ctrlKey || event.metaKey;
    if (primary && !event.shiftKey && event.key.toLowerCase() === "b") return "bold";
    if (primary && !event.shiftKey && event.key.toLowerCase() === "i") return "italic";
    if (primary && event.shiftKey && event.key.toLowerCase() === "x") return "strike";
    if (primary && !event.shiftKey && event.key.toLowerCase() === "k") return "link";
    if (primary && event.shiftKey && event.key === "7") return "number";
    if (primary && event.shiftKey && event.key === "8") return "bullet";
    if (primary && !event.shiftKey && event.key === "Enter") return "page-break";
    if (primary && event.shiftKey && event.key === "9") return "task";
    if (event.altKey && /^[1-4]$/.test(event.key)) return `heading${event.key}`;
    return null;
  }

  function editorLineHeight() {
    const lineHeight = parseFloat(getComputedStyle(editor).lineHeight);
    return Number.isFinite(lineHeight) && lineHeight > 0 ? lineHeight : 20;
  }

  function scrollState(element) {
    const range = Math.max(0, element.scrollHeight - element.clientHeight);
    const top = Math.max(0, Math.min(range, element.scrollTop));
    return {
      ratio: range > 0 ? top / range : 0,
      atStart: top <= 2,
      atEnd: range > 0 && range - top <= 2,
    };
  }

  function editorScrollAnchor() {
    const state = scrollState(editor);
    const paddingTop = parseFloat(getComputedStyle(editor).paddingTop) || 0;
    return {
      sourceLine: sourceLineAtOffset(wrapEnabled ? visualLineTops : null,
        wrapEnabled ? editor.scrollTop - paddingTop : editor.scrollTop, editorLineHeight()),
      ...state,
    };
  }

  let previewPositionCache = null;
  let cachedPreviewHeight = -1;
  let cachedPreviewWidth = -1;
  function invalidatePreviewPositions() { previewPositionCache = null; }
  if (typeof ResizeObserver !== "undefined") {
    new ResizeObserver(() => {
      invalidatePreviewPositions();
      if (updateInfrastructureResponsiveLayout(preview)) void renderMermaid();
    }).observe(preview);
  }
  if (typeof MutationObserver !== "undefined") {
    new MutationObserver(invalidatePreviewPositions).observe(preview, {
      subtree: true, childList: true, characterData: true,
      attributes: true, attributeFilter: ["open", "src", "class"],
    });
  }
  preview.addEventListener("toggle", invalidatePreviewPositions, true);
  preview.addEventListener("load", invalidatePreviewPositions, true);
  window.addEventListener("resize", invalidatePreviewPositions);
  window.addEventListener("resize", () => {
    repositionSelectedImageTools();
    if (virtualLayers.active) virtualLayers.sync();
    if (updateInfrastructureResponsiveLayout(preview)) void renderMermaid();
  });
  window.addEventListener("scroll", repositionSelectedImageTools, { passive: true, capture: true });
  document.fonts?.addEventListener?.("loadingdone", invalidatePreviewPositions);
  function previewLinePositions() {
    const height = preview.scrollHeight, width = preview.clientWidth;
    if (previewPositionCache && cachedPreviewHeight === height && cachedPreviewWidth === width) return previewPositionCache;
    const previewRect = preview.getBoundingClientRect();
    const positions = [];
    preview.querySelectorAll(".preview-source-line[data-source-line]").forEach(node => {
      const sourceLine = Number(node.dataset.sourceLine);
      if (!Number.isFinite(sourceLine) || sourceLine < 1 || !node.getClientRects().length) return;
      const isDetails = node.matches("details.markdown-details");
      const geometryNode = isDetails && node.open ? node.querySelector(":scope > summary") : node;
      if (!geometryNode?.getClientRects().length) return;
      const rect = geometryNode.getBoundingClientRect();
      const declaredEnd = Number(node.dataset.sourceEndLine);
      const sourceEndLine = isDetails && !node.open && Number.isFinite(declaredEnd) && declaredEnd >= sourceLine
        ? declaredEnd
        : sourceLine;
      positions.push({
        node,
        sourceLine,
        sourceEndLine,
        top: rect.top - previewRect.top + preview.scrollTop,
        bottom: rect.bottom - previewRect.top + preview.scrollTop,
      });
    });
    previewPositionCache = positions.sort((left, right) => left.top - right.top || left.sourceLine - right.sourceLine);
    cachedPreviewHeight = height;
    cachedPreviewWidth = width;
    return previewPositionCache;
  }

  function previewScrollAnchor() {
    const state = scrollState(preview);
    const positions = previewLinePositions();
    if (!positions.length) return { sourceLine: null, ...state };
    const paddingTop = parseFloat(getComputedStyle(preview).paddingTop) || 0;
    const viewportTop = preview.scrollTop + paddingTop;
    let currentIndex = positions.findIndex(position => position.bottom > viewportTop + 0.5);
    if (currentIndex < 0) currentIndex = positions.length - 1;
    const current = positions[currentIndex];
    if (current.sourceEndLine > current.sourceLine) {
      const progress = Math.max(0, Math.min(1, (viewportTop - current.top) / Math.max(1, current.bottom - current.top)));
      const sourceLine = current.sourceLine + progress * (current.sourceEndLine - current.sourceLine);
      return { sourceLine, ...state };
    }
    const next = positions.slice(currentIndex + 1).find(position => position.sourceLine > current.sourceEndLine && position.top > current.top + 0.5);
    if (!next) return { sourceLine: current.sourceLine, ...state };
    const progress = Math.max(0, Math.min(1, (viewportTop - current.top) / Math.max(1, next.top - current.top)));
    const sourceLine = current.sourceEndLine + progress * (next.sourceLine - current.sourceEndLine);
    return { sourceLine, ...state };
  }

  function activeScrollAnchor(view = renderedView) {
    return view === "preview" ? previewScrollAnchor() : editorScrollAnchor();
  }

  function setScrollRatio(element, ratio) {
    const range = Math.max(0, element.scrollHeight - element.clientHeight);
    element.scrollTop = Math.max(0, Math.min(range, ratio * range));
  }

  function scrollEditorToAnchor(anchor) {
    if (anchor?.atEnd) setScrollRatio(editor, 1);
    else if (anchor?.atStart) setScrollRatio(editor, 0);
    else if (Number.isFinite(anchor?.sourceLine)) {
      const range = Math.max(0, editor.scrollHeight - editor.clientHeight);
      const paddingTop = wrapEnabled ? (parseFloat(getComputedStyle(editor).paddingTop) || 0) : 0;
      editor.scrollTop = Math.max(0, Math.min(range, paddingTop + visualLineOffset(anchor.sourceLine)));
    } else setScrollRatio(editor, anchor?.ratio || 0);
    syncEditorLayers();
  }

  function scrollPreviewToAnchor(anchor) {
    if (anchor?.atEnd) {
      setScrollRatio(preview, 1);
      return;
    }
    if (anchor?.atStart) {
      setScrollRatio(preview, 0);
      return;
    }
    const positions = previewLinePositions();
    if (!Number.isFinite(anchor?.sourceLine) || !positions.length) {
      setScrollRatio(preview, anchor?.ratio || 0);
      return;
    }
    const sourceLine = Math.max(1, anchor.sourceLine);
    const covering = positions.find(position => position.sourceLine <= sourceLine && sourceLine <= position.sourceEndLine);
    let targetTop;
    if (covering) {
      const sourceSpan = covering.sourceEndLine - covering.sourceLine;
      const progress = sourceSpan > 0 ? (sourceLine - covering.sourceLine) / sourceSpan : 0;
      targetTop = covering.top + progress * Math.max(0, covering.bottom - covering.top);
    }
    if (!Number.isFinite(targetTop)) {
      const before = [...positions].reverse().find(position => position.sourceEndLine <= sourceLine);
      const after = positions.find(position => position.sourceLine >= sourceLine);
      if (before && after && after.sourceLine > before.sourceEndLine) {
        const progress = (sourceLine - before.sourceEndLine) / (after.sourceLine - before.sourceEndLine);
        targetTop = before.top + progress * (after.top - before.top);
      } else targetTop = (before || after)?.top;
    }
    if (!Number.isFinite(targetTop)) {
      setScrollRatio(preview, anchor.ratio || 0);
      return;
    }
    const paddingTop = parseFloat(getComputedStyle(preview).paddingTop) || 0;
    const range = Math.max(0, preview.scrollHeight - preview.clientHeight);
    preview.scrollTop = Math.max(0, Math.min(range, targetTop - paddingTop));
  }

  function restoreScrollAnchor(anchor) {
    requestAnimationFrame(() => {
      const view = activeView();
      if (view === "edit" || view === "split") scrollEditorToAnchor(anchor);
      if (view === "preview" || view === "split") scrollPreviewToAnchor(anchor);
    });
  }

  function applyUiPreservingScroll(options) {
    const anchor = activeScrollAnchor();
    applyUi(options);
    restoreScrollAnchor(anchor);
  }

  function syncPreviewScroll() {
    if (activeView() !== "split") return;
    scrollPreviewToAnchor(editorScrollAnchor());
  }

  function capturePreviewViewport(target) {
    if (!target || !preview.contains(target)) return null;
    const sourceLine = Number(target.dataset.sourceLine);
    const previewRect = preview.getBoundingClientRect();
    const targetRect = target.getBoundingClientRect();
    return {
      sourceLine: Number.isFinite(sourceLine) ? sourceLine : null,
      viewportOffset: targetRect.top - previewRect.top,
      scrollTop: preview.scrollTop,
      focused: document.activeElement === target,
    };
  }

  function restorePreviewViewport(snapshot) {
    if (!snapshot) return;
    const range = Math.max(0, preview.scrollHeight - preview.clientHeight);
    if (Number.isFinite(snapshot.sourceLine)) {
      const target = preview.querySelector(`.task-checkbox[data-source-line="${snapshot.sourceLine}"]`)
        || preview.querySelector(`.preview-source-line[data-source-line="${snapshot.sourceLine}"]`);
      if (target) {
        const previewRect = preview.getBoundingClientRect();
        const currentOffset = target.getBoundingClientRect().top - previewRect.top;
        preview.scrollTop = Math.max(0, Math.min(range, preview.scrollTop + currentOffset - snapshot.viewportOffset));
        if (snapshot.focused) target.focus({ preventScroll: true });
        return;
      }
    }
    preview.scrollTop = Math.max(0, Math.min(range, snapshot.scrollTop || 0));
  }

  let previewStale = true;
  let forcePreviewRender = false;
  let initialPreviewEnhancements = Promise.resolve();
  function renderNow() {
    const previewViewport = pendingPreviewViewport;
    const headingRevealPending = uiState.mode === "markdown" && location.hash
      && !/^#L[1-9]\d*$/i.test(location.hash)
      && lastRevealedHeadingHash !== location.hash;
    const previewNeededForPdf = forcePreviewRender || document.querySelector("#pdf-export-dialog")?.open;
    const buildPreview = activeView() !== "edit" || previewNeededForPdf || headingRevealPending;
    forcePreviewRender = false;
    if (buildPreview) {
      pendingPreviewViewport = null;
      const openDetailsLines = uiState.mode === "markdown"
        ? new Set([...preview.querySelectorAll("details.markdown-details[open][data-source-line]")].map(node => node.dataset.sourceLine))
        : new Set();
      const openInfrastructureLines = uiState.mode === "markdown"
        ? new Set([...preview.querySelectorAll(".infrastructure-diagram[data-source-line]")]
          .filter(node => node.querySelector("details.infrastructure-diagram__inventory[open]"))
          .map(node => node.dataset.sourceLine))
        : new Set();
      const infrastructureFocus = uiState.mode === "markdown"
        ? new Map([...preview.querySelectorAll(".infrastructure-diagram[data-source-line]")].map(node => {
          let selectedName = null;
          try { selectedName = JSON.parse(node.dataset.infraNames || "[]")[Number(node.dataset.infraSelected)] || null; } catch { /* ignore malformed metadata */ }
          return [node.dataset.sourceLine, {
            selectedName, animated: node.dataset.infraAnimated,
            nodes: node.dataset.infraNodes, configuredNodes: node.dataset.infraConfiguredNodes,
            engine: node.dataset.infraEngine, density: node.dataset.infraDensity,
            configuredDensity: node.dataset.infraConfiguredDensity, zoom: node.dataset.infraZoom,
            configuredZoom: node.dataset.infraConfiguredZoom, fit: node.dataset.infraFit,
            wheelRatio: node.dataset.infraWheelRatio,
          }];
        }))
        : new Map();
      if (uiState.mode === "markdown") {
        preview.classList.remove("preview--raw");
        preview.innerHTML = renderMarkdown(editor.value);
        preview.querySelectorAll("details.markdown-details[data-source-line]").forEach(node => {
          node.open = openDetailsLines.has(node.dataset.sourceLine);
        });
        preview.querySelectorAll(".infrastructure-diagram[data-source-line]").forEach(node => {
          const details = node.querySelector("details.infrastructure-diagram__inventory");
          if (details) details.open = openInfrastructureLines.has(node.dataset.sourceLine);
          const previous = infrastructureFocus.get(node.dataset.sourceLine);
          if (!previous) return;
          if (previous.animated) node.dataset.infraAnimated = previous.animated;
          if (previous.configuredZoom === node.dataset.infraConfiguredZoom) {
            if (previous.zoom) node.dataset.infraZoom = previous.zoom;
            if (previous.fit === "true") node.dataset.infraFit = "true";
            if (previous.wheelRatio) node.dataset.infraWheelRatio = previous.wheelRatio;
          }
          if (previous.nodes && previous.configuredNodes === node.dataset.infraConfiguredNodes)
            setInfrastructureNodeDensity(node, previous.nodes);
          if (previous.engine === "dagre" && node.dataset.infraEngine === "dagre"
            && previous.density && previous.configuredDensity === node.dataset.infraConfiguredDensity)
            setInfrastructureLayoutDensity(node, previous.density);
          if (!previous.selectedName) return;
          try {
            const index = JSON.parse(node.dataset.infraNames || "[]").indexOf(previous.selectedName);
            if (index >= 0) node.dataset.infraSelected = String(index);
          } catch { /* invalid diagram must not break preview */ }
        });
        scheduleAliasFileRefresh(editor.value);
        document.querySelector("#preview-label").textContent = "Preview (media / mermaid / markdown)";
        if (activeView() !== "edit" || previewNeededForPdf) {
          initialPreviewEnhancements = Promise.allSettled([renderMermaid(), renderCodeHighlight(), renderMediaPlayers()]);
        }
      } else {
        preview.classList.add("preview--raw");
        preview.innerHTML = editor.value.split("\n").map((line, index) => `<div class="preview-source-line preview-editable" data-source-line="${index + 1}">${escapeHtml(line) || "<br>"}</div>`).join("");
        document.querySelector("#preview-label").textContent = "Text preview";
      }
      previewStale = false;
      invalidatePreviewPositions();
    } else previewStale = true;
    mentionNavigator.render({ markdown: uiState.mode === "markdown" });
    if (buildPreview && previewLineToggle.checked && activeView() !== "edit") alignPreviewLineNumbers(preview);
    document.querySelector("#characters").textContent = `${editor.value.length} characters`;
    document.querySelector("#words").textContent = `${editor.value.trim() ? editor.value.trim().split(/\s+/).length : 0} words`;
    renderGutter();
    if (buildPreview) requestAnimationFrame(() => {
      if (previewViewport) restorePreviewViewport(previewViewport);
      else syncPreviewScroll();
      revealHeadingAnchor();
    });
  }
  async function finishInitialEditorBoot() {
    if (!bootLoading || bootFinishing || !bootDocumentReady || !bootFilesReady) return;
    bootFinishing = true;
    try {
      if (deferredRenderTimer !== null) {
        clearTimeout(deferredRenderTimer);
        deferredRenderTimer = null;
        firstDeferredRenderAt = 0;
      }
      renderNow();
      await initialPreviewEnhancements;
      await new Promise(resolve => requestAnimationFrame(resolve));
      bootLoading.complete("files");
      bootLoading.ready();
    } catch (error) {
      bootLoading.fail(error);
    }
  }

  const render = createRenderQueue(renderNow);
  let deferredRenderTimer = null;
  let firstDeferredRenderAt = 0;
  let lastLocalInputAt = -Infinity;
  function scheduleDocumentRender() {
    const now = performance.now();
    if (deferredRenderTimer === null) firstDeferredRenderAt = now;
    else clearTimeout(deferredRenderTimer);
    const activeTyping = now - lastLocalInputAt < 450;
    const delay = activeTyping ? 300 : Math.min(180, Math.max(0, 750 - (now - firstDeferredRenderAt)));
    deferredRenderTimer = setTimeout(() => {
      deferredRenderTimer = null;
      firstDeferredRenderAt = 0;
      render();
    }, delay);
  }
  function queueCollaborativeOperation(operation, ownerReplacements = []) {
    if (!collaboration.ready || !canEditDocument()) return false;
    try {
      collaboration.queue(operation, ownerReplacements);
      return true;
    } catch (error) {
      console.error("Failed to queue collaborative operation", error);
      saveState.textContent = "Synchronization error";
      socket?.stop();
      queueMicrotask(connect);
      return false;
    }
  }

  function flushCollaborativeUpdate() {
    clearTimeout(saveTimer);
    if (!canEditDocument()) {
      saveState.textContent = "Read only";
      return;
    }
    const pending = collaboration.sendable();
    if (!pending) {
      if (collaboration.outstanding) {
        flushRequested = Boolean(collaboration.buffer);
        saveState.textContent = "Saving…";
      } else if (!collaboration.buffer) {
        flushRequested = false;
        saveState.textContent = "Changes are saved automatically";
      }
      return;
    }
    const sent = socket?.update(
      pending.baseRevisionId,
      pending.updateId,
      pending.operation,
      pending.ownerReplacements,
    );
    if (!sent) {
      flushRequested = true;
      saveState.textContent = "Waiting for connection…";
      return;
    }
    collaboration.markSent(pending.updateId);
    flushRequested = false;
    saveState.textContent = "Saving…";
  }

  function scheduleDocumentSave() {
    clearTimeout(saveTimer);
    if (!canEditDocument()) {
      saveState.textContent = "Read only";
      return;
    }
    saveState.textContent = "Saving…";
    saveTimer = setTimeout(flushCollaborativeUpdate, 250);
  }

  function queueOwnerReplacement(owner, replacement) {
    if (!owner || !replacement) return;
    if (queueCollaborativeOperation(identityOperation(editor.value.length), [{ owner, replacement }])) {
      scheduleDocumentSave();
    }
  }

  function restoreHistorySnapshot(snapshot) {
    if (!snapshot || !canEditDocument()) return;
    mentionAutocomplete.close();
    const previous = editor.value;
    const viewportScrollTop = editor.scrollTop;
    const viewportScrollLeft = editor.scrollLeft;
    const maxOffset = snapshot.content.length;
    const selectionStart = Math.min(snapshot.selectionStart ?? maxOffset, maxOffset);
    const selectionEnd = Math.min(snapshot.selectionEnd ?? selectionStart, maxOffset);
    applyingHistory = true;
    editor.value = snapshot.content;
    authorship = parseAuthorship(snapshot.content, snapshot.ownerMap);
    previousContent = snapshot.content;
    editor.setSelectionRange(selectionStart, selectionEnd, snapshot.selectionDirection || "none");
    render();
    editor.scrollTop = viewportScrollTop;
    editor.scrollLeft = viewportScrollLeft;
    syncEditorLayers();
    applyingHistory = false;
    editor.focus({ preventScroll: true });
    queueCollaborativeOperation(operationFromEdit(previous, snapshot.content, authorship));
    scheduleDocumentSave();
  }
  function activeView() {
    return singlePaneQuery.matches ? compactView : uiState.view;
  }

  function applyToolbarCollapsed() {
    document.body.classList.toggle("toolbar-collapsed", toolbarCollapsed);
    if (!toolbarCollapseToggle) return;
    const label = toolbarCollapsed ? "Show editor toolbar" : "Hide editor toolbar";
    toolbarCollapseToggle.setAttribute("aria-pressed", String(toolbarCollapsed));
    toolbarCollapseToggle.setAttribute("aria-label", label);
    toolbarCollapseToggle.title = label;
    toolbarCollapseToggle.querySelector(".toolbar-collapse-toggle__icon").textContent = toolbarCollapsed ? "⌄" : "⌃";
  }

  function applyNavbarCollapsed() {
    document.body.classList.toggle("navbar-collapsed", navbarCollapsed);
    if (!navbarCollapseToggle) return;
    const label = navbarCollapsed ? "Show navigation bar" : "Hide navigation bar";
    navbarCollapseToggle.setAttribute("aria-pressed", String(navbarCollapsed));
    navbarCollapseToggle.setAttribute("aria-label", label);
    navbarCollapseToggle.title = label;
  }

  function applyUi({ write = false, replace = false } = {}) {
    const view = activeView();
    renderedView = view;
    editorWorkspace.className = `workspace view-${view} editor-workspace-font-${fontFamily.value}`;
    editorWorkspace.style.setProperty("--editor-font-size", `${fontSize.value}px`);
    document.body.classList.toggle("compact-editor", compactToggle.checked);
    document.body.classList.toggle("compact-note-layout", compactLayoutQuery.matches);
    applyToolbarCollapsed();
    applyNavbarCollapsed();
    document.querySelectorAll("[data-view]").forEach(button => {
      const active = button.dataset.view === view;
      button.classList.toggle("active", active);
      button.setAttribute("aria-pressed", String(active));
    });
    const markdown = uiState.mode === "markdown";
    const modeName = markdown ? "Markdown" : "Text";
    modeToggle.classList.toggle("active", markdown);
    modeToggle.setAttribute("aria-pressed", String(markdown));
    modeToggle.title = modeName;
    modeToggle.setAttribute("aria-label", modeName);
    modeToggle.querySelector(".control-label-full").textContent = modeName;
    modeToggle.querySelector(".control-label-short").textContent = markdown ? "M" : "T";
    render();
    if (write) writeEditorState(uiState, { replace });
    updateAddressLabel();
  }
  function previewEditSnapshot() {
    const target = document.activeElement?.closest?.('.preview-editable[contenteditable="true"]');
    if (!target || !preview.contains(target)) return null;
    return {
      index: [...preview.querySelectorAll(".preview-editable")].indexOf(target),
      offset: previewCaretOffset(target),
      raw: target.dataset.rawSourceEdit === "true",
    };
  }

  function restorePreviewEdit(snapshot) {
    if (!snapshot || snapshot.index < 0) return;
    const target = preview.querySelectorAll(".preview-editable")[snapshot.index];
    if (!target) return;
    activatePreviewEdit(target, snapshot.offset);
    if (snapshot.raw) editRawPreviewLine(target);
  }

  function applyEditorDocument(content, ownerMap, { resetHistory = true } = {}) {
    if (content !== editor.value) mentionAutocomplete.close();
    if (content === editor.value) {
      if (ownerMap != null) authorship = adoptCurrentOwnerAliases(parseAuthorship(content, ownerMap), content.length);
      previousContent = content;
      editHistory.syncCurrent();
      scheduleDocumentRender();
      requestAnimationFrame(revealLinkedLine);
      return;
    }
    const previewSnapshot = previewEditSnapshot();
    const previous = editor.value, start = editor.selectionStart, end = editor.selectionEnd, direction = editor.selectionDirection, scrollTop = editor.scrollTop, scrollLeft = editor.scrollLeft;
    const initialLoad = editHistory.index < 0;
    const mapped = initialLoad
      ? { start: 0, end: 0 }
      : mapSelectionThroughEdit(previous, content, start, end);
    applyingRemote = true;
    editor.value = content;
    authorship = adoptCurrentOwnerAliases(parseAuthorship(content, ownerMap), content.length);
    previousContent = content;
    editor.setSelectionRange(mapped.start, mapped.end, direction);
    editor.scrollTop = initialLoad ? 0 : scrollTop;
    editor.scrollLeft = scrollLeft;
    applyingRemote = false;
    if (resetHistory) editHistory.reset();
    else editHistory.syncCurrent();
    scheduleDocumentRender();
    editor.scrollTop = initialLoad ? 0 : scrollTop;
    editor.scrollLeft = scrollLeft;
    syncEditorLayers();
    restorePreviewEdit(previewSnapshot);
    requestAnimationFrame(revealLinkedLine);
  }

  function applyCollaborativeView({ resetHistory = false } = {}) {
    const local = collaboration.localDocument();
    applyEditorDocument(local.content, local.ownerMap, { resetHistory });
  }

  function recoverCollaborativeSnapshot(message, reason = "resync") {
    try {
      const result = collaboration.resynchronize(message);
      if (result.replayed) {
        flushRequested = true;
        toast.info(reason === "resync" ? "Pending edits were merged after reconnecting." : "A missed update was merged with your local edits.", { title: "Changes synchronized", duration: 5200 });
      }
    } catch (error) {
      console.error("Failed to transform pending changes during resynchronization", error);
      const localContent = editor.value;
      const serverContent = String(message?.content || "");
      const serverOwnerMap = message?.owner_map == null ? "[]" : String(message.owner_map);
      const revisionId = Number(message?.revision_id) || 0;
      const separator = serverContent && !serverContent.endsWith("\n") ? "\n\n" : "";
      const recoveryContent = `${serverContent}${separator}<!-- Rustpad local recovery -->\n${localContent}`;
      collaboration.initialize(serverContent, serverOwnerMap, revisionId);
      if (new TextEncoder().encode(recoveryContent).length <= 2_000_000) {
        collaboration.queue(
          operationFromEdit(serverContent, recoveryContent, parseAuthorship(recoveryContent, "[]")),
        );
        flushRequested = true;
        toast.warning("A sync conflict occurred. Your local changes were preserved in a recovery block.", { title: "Local changes recovered", duration: 7000 });
      } else {
        toast.danger("The recovery copy is larger than the document size limit.", { title: "Recovery failed", duration: 7000 });
      }
    }
    applyCollaborativeView({ resetHistory: true });
    if (collaboration.buffer) scheduleDocumentSave();
  }


  function integrateCollaborativeEnvelope(message, { renderView = true } = {}) {
    const result = collaboration.integrate(message);
    if (result.duplicate) return result;
    if (message.content != null && String(message.content) !== collaboration.serverContent) {
      throw new Error("Server snapshot does not match the collaborative operation");
    }
    if (message.owner_map != null) collaboration.serverOwnerMap = String(message.owner_map);
    if (renderView && !result.ownAck) applyCollaborativeView({ resetHistory: result.remote });
    return result;
  }

  function handleCollaborativeAuthentication(message) {
    const revisionId = Number(message.revision_id) || 0;
    if (!collaboration.ready) {
      collaboration.initialize(message.content, message.owner_map, revisionId);
      applyCollaborativeView({ resetHistory: true });
      return;
    }
    if (message.resync_required) {
      recoverCollaborativeSnapshot(message, "resync");
      return;
    }
    let resetHistory = false;
    try {
      for (const operation of message.catchup_operations || []) {
        const result = integrateCollaborativeEnvelope(operation, { renderView: false });
        resetHistory ||= result.remote;
      }
      collaboration.adoptCanonicalSnapshot(message.content, message.owner_map, revisionId);
      applyCollaborativeView({ resetHistory });
    } catch (error) {
      console.error("Failed to apply collaborative catch-up", error);
      recoverCollaborativeSnapshot(message, error instanceof CollaborationRevisionGapError ? "gap" : "resync");
    }
  }

  function resendOutstandingUpdate() {
    const pending = collaboration.outstanding;
    if (!pending || !canEditDocument()) return;
    const sent = socket?.update(
      collaboration.revisionId,
      pending.updateId,
      pending.operation,
      pending.ownerReplacements,
    );
    if (sent) saveState.textContent = "Saving…";
    else flushRequested = true;
  }

  function handleCollaborativeDocument(message) {
    try {
      const result = integrateCollaborativeEnvelope(message);
      if (result.duplicate) return;
      const timestamp = formatTime(message.updated_at, { hour: "2-digit", minute: "2-digit" });
      if (collaboration.hasPending()) saveState.textContent = "Saving…";
      else saveState.textContent = editor.readOnly ? "Read only" : `${message.author ? `${message.author} · ` : ""}${timestamp}`;
      if (result.ownAck && collaboration.buffer && flushRequested) flushCollaborativeUpdate();
    } catch (error) {
      console.error("Failed to integrate collaborative update", error);
      saveState.textContent = "Resynchronizing…";
      socket?.stop();
      queueMicrotask(connect);
    }
  }

  const { loadFiles, initialFilesReady } = bindNoteFiles({
    editor, toast, getAccessToken: () => accessToken,
    getUploadMaxSize: () => Number(info?.upload_max_size_bytes) || 0,
    canDelete: () => Boolean(info?.can_delete_files),
    getDeleteRestrictionMessage: () => {
      if (info?.note_protected && !info?.can_delete_files) {
        return "This note is protected. Only its owner can delete files.";
      }
      if (info?.access_level !== "write") return "Read-write access is required to delete files.";
      if (!info?.can_delete_files) return "Only the note owner can delete files.";
      return "";
    },
    canUpload: () => Boolean(info?.can_upload_files),
    canEdit: canEditDocument,
    endpoints: adapter.fileEndpoints,
    onFilesChanged: files => updateMarkdownFiles(files, { rerender: true }),
  });
  refreshFilesForAliases = () => loadFiles();
  preview.addEventListener("pointerdown", event => {
    const frame = event.target instanceof Element ? event.target.closest(".markdown-alias-image") : null;
    if (frame && event.target.closest(".image-alias-resize")) startImageResize(event, frame);
  });
  preview.addEventListener("click", event => {
    const frame = event.target instanceof Element ? event.target.closest(".markdown-alias-image") : null;
    if (!frame) {
      clearSelectedImageFrame();
      return;
    }
    event.stopImmediatePropagation();
    if (!canEditDocument()) return;
    if (!(event.target instanceof HTMLInputElement)) event.preventDefault();
    selectImageFrame(frame);
    const alignment = event.target.closest("[data-image-align]");
    if (alignment) {
      updateImageFrameAlias(frame, { align: alignment.dataset.imageAlign || null });
      return;
    }
    if (event.target.closest("[data-image-size-apply]")) {
      applyImageSizeFromTools(frame);
      return;
    }
    if (event.target.closest("[data-image-size-reset]")) {
      updateImageFrameAlias(frame, { width: null, height: null });
    }
  });
  preview.addEventListener("input", event => {
    if (!(event.target instanceof HTMLInputElement)) return;
    if (!event.target.matches("[data-image-width-input], [data-image-height-input]")) return;
    const frame = event.target.closest(".markdown-alias-image");
    if (frame) syncImageSizeInput(frame, event.target);
  });
  preview.addEventListener("change", event => {
    if (!(event.target instanceof HTMLInputElement) || !event.target.matches("[data-image-aspect-lock]")) return;
    keepImageAspectRatio = event.target.checked;
  });
  preview.addEventListener("keydown", event => {
    const frame = event.target instanceof Element ? event.target.closest(".markdown-alias-image") : null;
    if (!frame) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopImmediatePropagation();
      clearSelectedImageFrame();
      return;
    }
    if (event.key === "Enter" && event.target.matches("[data-image-width-input], [data-image-height-input]")) {
      event.preventDefault();
      event.stopImmediatePropagation();
      applyImageSizeFromTools(frame);
    }
  });
  document.addEventListener("pointerdown", event => {
    const active = selectedImageFrame();
    if (active && !(event.target instanceof Node && active.contains(event.target))) clearSelectedImageFrame();
  }, { capture: true });
  function connect() {
    socket?.stop();
    socket = adapter.createSocket({
      password,
      accessToken,
      nickname,
      color: currentUserColor() || null,
      sessionToken: null,
      guestId: getGuestId(),
      clientId: collaborationClientId,
      getKnownRevision: () => collaboration.ready ? collaboration.revisionId : null,
      onStatus: handleSocketStatus,
      onAuthenticated: message => {
        resourceUnlocked = true;
        if (passwordDialog.open) passwordDialog.close();
        const readOnly = message.access_level === "read_only";
        setDocumentReadOnly(readOnly);
        accessLevel.textContent = readOnly ? "Access: read only" : "Access: full";
        if (readOnly) {
          collaboration.initialize(message.content, message.owner_map, message.revision_id);
          applyCollaborativeView({ resetHistory: true });
          flushRequested = false;
          saveState.textContent = "Read only";
          bootDocumentReady = true;
          void finishInitialEditorBoot();
          return;
        }
        handleCollaborativeAuthentication(message);
        if (collaboration.outstanding) resendOutstandingUpdate();
        else if (collaboration.buffer) flushCollaborativeUpdate();
        else saveState.textContent = "Changes are saved automatically";
        editor.focus();
        bootDocumentReady = true;
        void finishInitialEditorBoot();
      },
      onDocument: handleCollaborativeDocument,
      onResync: message => recoverCollaborativeSnapshot(message, "resync"),
      onPresence: updatePresence,
      onLatency: updateLatency,
      onDiagnostics: renderConnectionDiagnostics,
      onChat: appendChatMessage,
      onPasswordRequired: async () => {
        resourceUnlocked = false;
        info = { ...info, protected: true, access_level: "none", can_set_password: false };
        updatePageControls();
        clearTimeout(saveTimer);
        saveState.textContent = collaboration.hasPending()
          ? "Password required — pending changes kept"
          : "Password required";
        setDocumentReadOnly(true, "Password required");
        document.querySelector("#password-error").textContent = "A password was set for this note. Enter it to continue.";
        toast.warning("A password was set for this note. Enter it to continue editing.", { title: "Password required", duration: 6500 });
        if (!passwordDialog.open) passwordDialog.showModal();
        document.querySelector("#open-password")?.focus();
        releaseBootForAccessDialog();
        try {
          await loadNoteInfo();
          adapter.configureView?.(info);
          updatePageControls();
        } catch { }
      },
      onError: message => {
        hideConnectionNotice();
        const friendly = /read-only access/i.test(message) ? "This note is read only. Enter the password or ask the owner to grant write access." : message;
        if (/read-only access/i.test(message)) {
          toast.warning(friendly, { title: "Read-only access", duration: 6500 });
          accessLevel.textContent = "Access: read only";
          setDocumentReadOnly(true, "Read only — changes not saved");
          collaboration.initialize(collaboration.serverContent, collaboration.serverOwnerMap, collaboration.revisionId);
          applyCollaborativeView({ resetHistory: true });
          flushRequested = false;
          queueMicrotask(connect);
          return;
        }
        clearTimeout(saveTimer);
        if (saveState.textContent === "Saving…") saveState.textContent = "Save failed";
        if (/nickname|session|account/i.test(message)) {
          if (!identityDialog.open) identityDialog.showModal();
          releaseBootForAccessDialog();
          return;
        }
        if (info?.protected && isResourceAccessError(message)) {
          resourceUnlocked = false;
          setDocumentReadOnly(true, "Password required");
          document.querySelector("#password-error").textContent = friendly;
          if (!passwordDialog.open) passwordDialog.showModal();
          document.querySelector("#open-password")?.focus();
          releaseBootForAccessDialog();
          return;
        }
        // Further typing could not be saved any more; the text stays on screen to copy.
        if (/moved or deleted/i.test(message)) setDocumentReadOnly(true, "Save failed");
        toast.danger(friendly, { title: "Editor connection error" });
      },
    });
    socket.connect();
  }
  bindIdentityDialog({ dialog: identityDialog, onIdentity: async (value, session) => { nickname = value; accountSession = session || await validateCurrentSession(); accessToken = shareToken || getAccessToken(adapter.access.kind, adapter.access.key); identityDialog.close(); updateCurrentUser(); await loadNoteInfo(); applyNoteInfo(); if (info.protected && info.access_level === "none") passwordDialog.showModal(); else { loadFiles(); connect(); } } });
  identityDialog.addEventListener("close", () => { if (!nickname) queueMicrotask(() => { if (!identityDialog.open) identityDialog.showModal(); }); });
  async function showSystemNotFound() {
    try {
      const response = await fetch(`${location.pathname.replace(/\/$/, "")}/__not_found__`, {
        cache: "no-store",
        credentials: "same-origin",
      });
      const html = await response.text();
      replaceDocument(html);
    } catch {
      document.body.textContent = "404 Not Found";
    }
  }

  async function initialize() {
    applyUi();
    try {
      accountSession = await validateCurrentSession();
      nickname = accountSession?.nickname || getNickname();
      if (!nickname) {
        if (!identityDialog.open) identityDialog.showModal();
        releaseBootForAccessDialog();
        return;
      }

      accessToken = shareToken || getAccessToken(adapter.access.kind, adapter.access.key);
      await loadNoteInfo();
      bootLoading?.complete("access");
      applyNoteInfo();
      applyUi({ write: true, replace: true });
      updateCurrentUser();
      if (info.protected && info.access_level === "none") {
        passwordDialog.showModal();
        releaseBootForAccessDialog();
      } else {
        void loadFiles();
        void initialFilesReady.then(() => {
          bootFilesReady = true;
          void finishInitialEditorBoot();
        });
        connect();
      }
    } catch (e) {
      if (e.status === 403 || e.status === 404) {
        await showSystemNotFound();
        return;
      }
      bootLoading?.fail(e);
      document.body.innerHTML = `<main class="error-page"><div><h1>Page could not be loaded</h1><p>${escapeHtml(e.message)}</p></div></main>`;
    }
  }

  document.querySelectorAll("[data-view]").forEach(button => button.addEventListener("click", () => {
    const anchor = activeScrollAnchor();
    if (singlePaneQuery.matches) {
      compactView = button.dataset.view === "preview" ? "preview" : "edit";
      applyUi();
      restoreScrollAnchor(anchor);
      return;
    }
    uiState = { ...uiState, view: button.dataset.view };
    applyUi({ write: true });
    restoreScrollAnchor(anchor);
  }));
  singlePaneQuery.addEventListener("change", () => applyUiPreservingScroll());
  compactLayoutQuery.addEventListener("change", () => applyUiPreservingScroll());
  const headerMenuToggle = document.querySelector("#header-menu-toggle");
  const headerActions = document.querySelector("#header-actions");
  const setHeaderMenuOpen = open => {
    headerActions.classList.toggle("is-open", open);
    headerMenuToggle.setAttribute("aria-expanded", String(open));
    headerMenuToggle.setAttribute("aria-label", open ? "Close navigation menu" : "Open navigation menu");
  };
  headerMenuToggle.addEventListener("click", event => {
    event.stopPropagation();
    setHeaderMenuOpen(!headerActions.classList.contains("is-open"));
  });
  headerActions.addEventListener("click", event => {
    const button = event.target.closest("button");
    if (compactLayoutQuery.matches && button && !button.closest(".page-settings-menu")) {
      setHeaderMenuOpen(false);
    }
  });
  document.addEventListener("click", event => {
    if (!event.target.closest(".header-navigation")) setHeaderMenuOpen(false);
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape") setHeaderMenuOpen(false);
  });
  compactLayoutQuery.addEventListener("change", event => {
    if (!event.matches) setHeaderMenuOpen(false);
  });
  const mobileEditorOptions = document.querySelector("#mobile-editor-options");
  const markdownMore = document.querySelector(".markdown-more");
  const mobileToolbarQuery = matchMedia("(max-width: 720px)");
  document.addEventListener("pointerdown", event => {
    if (mobileEditorOptions?.open && !event.target.closest("#mobile-editor-options")) {
      mobileEditorOptions.open = false;
    }
    if (mobileToolbarQuery.matches && markdownMore?.open && !markdownMore.contains(event.target)) {
      markdownMore.open = false;
    }
  }, { passive: true });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && mobileEditorOptions?.open) mobileEditorOptions.open = false;
  });
  modeToggle.addEventListener("click", () => { uiState = { ...uiState, mode: uiState.mode === "markdown" ? "text" : "markdown" }; applyUiPreservingScroll({ write: true }); });
  toolbarCollapseToggle?.addEventListener("click", () => { toolbarCollapsed = !toolbarCollapsed; localStorage.setItem(notePreferenceKey("toolbar-collapsed"), toolbarCollapsed ? "on" : "off"); applyUiPreservingScroll(); scheduleEditorSettingsSave({ personal: true }); });
  navbarCollapseToggle?.addEventListener("click", () => { navbarCollapsed = !navbarCollapsed; localStorage.setItem(notePreferenceKey("navbar-collapsed"), navbarCollapsed ? "on" : "off"); if (navbarCollapsed) setHeaderMenuOpen(false); applyUiPreservingScroll(); scheduleEditorSettingsSave({ personal: true }); });
  lineToggle.addEventListener("change", () => { localStorage.setItem(notePreferenceKey("line-numbers"), lineToggle.checked ? "on" : "off"); syncMobileEditorControls(); renderGutter(); scheduleEditorSettingsSave({ personal: true }); });
  previewLineToggle.addEventListener("change", () => { localStorage.setItem(notePreferenceKey("preview-line-numbers"), previewLineToggle.checked ? "on" : "off"); syncMobileEditorControls(); renderGutter(); if (previewLineToggle.checked && activeView() !== "edit") alignPreviewLineNumbers(preview); scheduleEditorSettingsSave({ personal: true }); });
  compactToggle.addEventListener("change", () => { localStorage.setItem(notePreferenceKey("compact"), compactToggle.checked ? "on" : "off"); syncMobileEditorControls(); applyUiPreservingScroll(); scheduleEditorSettingsSave({ personal: true }); });
  lineLinksToggle.addEventListener("change", () => { localStorage.setItem(notePreferenceKey("line-links"), lineLinksToggle.checked ? "on" : "off"); syncMobileEditorControls(); renderGutter(); scheduleEditorSettingsSave({ personal: true }); });
  fontFamily.addEventListener("change", () => { localStorage.setItem(notePreferenceKey("font-family"), fontFamily.value); syncMobileEditorControls(); applyUiPreservingScroll(); scheduleEditorSettingsSave({ personal: true }); });
  fontSize.addEventListener("change", () => { localStorage.setItem(notePreferenceKey("font-size"), fontSize.value); syncMobileEditorControls(); applyUiPreservingScroll(); scheduleEditorSettingsSave({ personal: true }); });
  const mirrorMobileControl = (mobileControl, desktopControl) => mobileControl?.addEventListener("change", () => {
    if (desktopControl instanceof HTMLInputElement && desktopControl.type === "checkbox") desktopControl.checked = mobileControl.checked;
    else desktopControl.value = mobileControl.value;
    desktopControl.dispatchEvent(new Event("change", { bubbles: true }));
  });
  mirrorMobileControl(mobileFontFamily, fontFamily);
  mirrorMobileControl(mobileFontSize, fontSize);
  mirrorMobileControl(mobileLineToggle, lineToggle);
  mirrorMobileControl(mobilePreviewLineToggle, previewLineToggle);
  mirrorMobileControl(mobileCompactToggle, compactToggle);
  mirrorMobileControl(mobileLineLinksToggle, lineLinksToggle);
  document.querySelector("#mobile-files-button")?.addEventListener("click", () => document.querySelector("#files-button")?.click());
  const compactBubbleQuery = matchMedia("(max-width: 1499px)");
  const roomPopover = roomDetails.querySelector(".room-popover");
  function setMobileChatOpen(open) {
    if (!roomPopover) return;
    if (open && compactBubbleQuery.matches) {
      roomDetails.classList.add("is-mobile-open");
      roomPopover.classList.add("is-mobile-open");
      document.body.append(roomPopover);
      roomDetails.open = true;
      clearUnread();
      requestAnimationFrame(() => chatInput.focus());
      return;
    }
    roomDetails.open = false;
    roomDetails.classList.remove("is-mobile-open");
    roomPopover.classList.remove("is-mobile-open");
    if (roomPopover.parentElement !== roomDetails) roomDetails.append(roomPopover);
  }
  document.querySelector("#mobile-chat-button")?.addEventListener("click", event => {
    event.stopPropagation();
    setMobileChatOpen(true);
  });
  document.addEventListener("click", event => {
    if (roomDetails.classList.contains("is-mobile-open") && !event.target.closest("#mobile-chat-button, #room-details, .room-popover.is-mobile-open")) setMobileChatOpen(false);
  });
  compactBubbleQuery.addEventListener("change", event => { if (!event.matches && roomDetails.classList.contains("is-mobile-open")) setMobileChatOpen(false); });
  const mobileBubble = document.querySelector("#mobile-editor-bubble");
  const mobileBubbleDrag = document.querySelector("#mobile-bubble-drag");
  const bubblePositionKey = `rustpad:mobile-bubble:${adapter.access.kind}`;
  function clampBubblePosition(left, top) {
    const rect = mobileBubble.getBoundingClientRect();
    const margin = 8;
    return {
      left: Math.min(Math.max(margin, left), Math.max(margin, innerWidth - rect.width - margin)),
      top: Math.min(Math.max(margin, top), Math.max(margin, innerHeight - rect.height - margin)),
    };
  }
  function placeMobileBubble(position) {
    if (!mobileBubble || !position) return;
    const next = clampBubblePosition(Number(position.left), Number(position.top));
    if (!Number.isFinite(next.left) || !Number.isFinite(next.top)) return;
    mobileBubble.style.left = `${next.left}px`;
    mobileBubble.style.top = `${next.top}px`;
    mobileBubble.style.right = "auto";
    mobileBubble.style.bottom = "auto";
  }
  try { placeMobileBubble(JSON.parse(localStorage.getItem(bubblePositionKey) || "null")); } catch { }
  mobileBubbleDrag?.addEventListener("pointerdown", event => {
    if (!mobileBubble || !compactBubbleQuery.matches) return;
    event.preventDefault();
    const rect = mobileBubble.getBoundingClientRect();
    const offsetX = event.clientX - rect.left, offsetY = event.clientY - rect.top;
    mobileBubble.classList.add("is-dragging");
    mobileBubbleDrag.setPointerCapture(event.pointerId);
    const move = moveEvent => placeMobileBubble({ left: moveEvent.clientX - offsetX, top: moveEvent.clientY - offsetY });
    const end = () => {
      mobileBubble.classList.remove("is-dragging");
      mobileBubbleDrag.removeEventListener("pointermove", move);
      mobileBubbleDrag.removeEventListener("pointerup", end);
      mobileBubbleDrag.removeEventListener("pointercancel", end);
      const finalRect = mobileBubble.getBoundingClientRect();
      localStorage.setItem(bubblePositionKey, JSON.stringify({ left: finalRect.left, top: finalRect.top }));
    };
    mobileBubbleDrag.addEventListener("pointermove", move);
    mobileBubbleDrag.addEventListener("pointerup", end);
    mobileBubbleDrag.addEventListener("pointercancel", end);
  });
  window.addEventListener("resize", () => { if (mobileBubble?.style.left) placeMobileBubble(mobileBubble.getBoundingClientRect()); });
  const cancelledPreviewEdits = new WeakSet();
  function commitPreviewEdit(target, { focusNextLine = false } = {}) {
    if (!canEditDocument()) { render(); return; }
    const lineIndex = Number(target.dataset.sourceLine) - 1;
    if (lineIndex < 0) return;
    const value = markdownFromPreview(target);
    const lines = editor.value.split("\n");
    if (target.dataset.rawSourceEdit === "true") {
      if (value === lines[lineIndex]) {
        render();
        return;
      }
      lines[lineIndex] = value.replace(/\n/g, "");
      editor.value = lines.join("\n");
      editor.dispatchEvent(new Event("input", { bubbles: true }));
      return;
    }
    if (!focusNextLine && value === target.dataset.originalValue) {
      deactivatePreviewEdit(target);
      return;
    }
    if (focusNextLine) cancelledPreviewEdits.add(target);
    if (target.dataset.tableCell !== undefined) {
      lines[lineIndex] = replaceTableCell(lines[lineIndex], Number(target.dataset.tableCell), value.replace(/\n/g, " "));
      if (focusNextLine) lines.splice(lineIndex + 1, 0, "");
    } else {
      const prefix = target.dataset.sourcePrefix || "", suffix = target.dataset.sourceSuffix || "";
      const editedLines = value.split("\n");
      const replacements = editedLines.map((part, index) => `${index === 0 ? prefix : ""}${part}${index === editedLines.length - 1 ? suffix : ""}`);
      lines.splice(lineIndex, 1, ...replacements);
    }
    editor.value = lines.join("\n");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
    if (focusNextLine) {
      const nextLine = lineIndex + Math.max(2, value.split("\n").length);
      const next = preview.querySelector(`[data-source-line="${nextLine}"].preview-editable`);
      if (next) activatePreviewEdit(next, 0);
    }
  }
  function editRawPreviewLine(target) {
    if (!canEditDocument()) return;
    const lineIndex = Number(target.dataset.sourceLine) - 1;
    const lines = editor.value.split("\n");
    if (lineIndex < 0 || lineIndex >= lines.length) return;
    const caretOffset = Math.min(previewCaretOffset(target), lines[lineIndex].length);
    target.setAttribute("contenteditable", "true");
    target.setAttribute("spellcheck", "true");
    target.classList.add("preview-editable--active");
    target.dataset.rawSourceEdit = "true";
    target.dataset.originalValue = lines[lineIndex];
    target.textContent = lines[lineIndex];
    target.classList.add("preview-editable--source");
    target.focus({ preventScroll: true });
    placePreviewCaret(target, caretOffset);
  }

  function insertPreviewLineBreak(target) {
    if (!canEditDocument()) return;
    const lineIndex = Number(target.dataset.sourceLine) - 1;
    if (lineIndex < 0) return;
    const lines = editor.value.split("\n");
    const value = markdownFromPreview(target);
    let insertedLineIndex;
    if (target.dataset.tableCell !== undefined) {
      lines[lineIndex] = replaceTableCell(lines[lineIndex], Number(target.dataset.tableCell), value.replace(/\n/g, " "));
      insertedLineIndex = lineIndex + 1;
      lines.splice(insertedLineIndex, 0, "");
    } else {
      const prefix = target.dataset.sourcePrefix || "", suffix = target.dataset.sourceSuffix || "";
      const editedLines = value.split("\n");
      const replacements = editedLines.map((part, index) => `${index === 0 ? prefix : ""}${part}${index === editedLines.length - 1 ? suffix : ""}`);
      insertedLineIndex = lineIndex + replacements.length;
      lines.splice(lineIndex, 1, ...replacements, "");
    }
    cancelledPreviewEdits.add(target);
    editor.value = lines.join("\n");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
    const sourceLine = insertedLineIndex + 1;
    const restoreFocus = () => {
      const next = preview.querySelector(`[data-source-line="${sourceLine}"].preview-editable`);
      if (!next) return;
      activatePreviewEdit(next, 0);
    };
    restoreFocus();
    queueMicrotask(() => {
      const active = document.activeElement;
      if (!active || active === document.body || !preview.contains(active)) restoreFocus();
    });
  }
  document.querySelectorAll("[data-authorship-mode]").forEach(button => button.addEventListener("click", () => {
    if (!info?.can_manage_authorship) return;
    authorshipMode = button.dataset.authorshipMode === "full" ? "full" : "simple";
    updateAuthorshipControls();
    syncMobileEditorControls();
    renderGutter();
    scheduleEditorSettingsSave({ authorship: true });
  }));
  authorshipColorsToggle?.addEventListener("change", () => {
    if (!info?.can_manage_authorship) return;
    authorshipColorsEnabled = authorshipColorsToggle.checked;
    updateAuthorshipControls();
    syncMobileEditorControls();
    renderGutter();
    scheduleEditorSettingsSave({ authorship: true });
  });
  wrapToggle.addEventListener("change", () => {
    if (!info?.can_manage_authorship) return;
    const anchor = editorScrollAnchor();
    wrapEnabled = wrapToggle.checked;
    wrapLayout.invalidate();
    updateAuthorshipControls();
    renderGutter();
    scrollEditorToAnchor(anchor);
    scheduleEditorSettingsSave({ authorship: true });
  });
  function personalEditorSettingsPayload() {
    return {
      compact_view: compactToggle.checked,
      editor_line_numbers: lineToggle.checked,
      preview_line_numbers: previewLineToggle.checked,
      line_links: lineLinksToggle.checked,
      toolbar_collapsed: toolbarCollapsed,
      navbar_collapsed: navbarCollapsed,
      font_family: fontFamily.value,
      font_size: Number(fontSize.value),
    };
  }

  function scheduleEditorSettingsSave({ personal = false, authorship = false } = {}) {
    if (personal && info?.personal_editor_settings) pendingPersonalSettingsSave = true;
    if (authorship && info?.can_manage_authorship) pendingAuthorshipSettingsSave = true;
    if (!info?.can_save_editor_settings || (!pendingPersonalSettingsSave && !pendingAuthorshipSettingsSave)) return;
    clearTimeout(editorSettingsSaveTimer);
    editorSettingsSaveTimer = window.setTimeout(flushEditorSettingsSave, 250);
  }

  async function flushEditorSettingsSave() {
    if (editorSettingsSaveInFlight || !info?.can_save_editor_settings) return;
    const savePersonal = pendingPersonalSettingsSave;
    const saveAuthorship = pendingAuthorshipSettingsSave && info.can_manage_authorship;
    if (!savePersonal && !saveAuthorship) return;
    pendingPersonalSettingsSave = false;
    pendingAuthorshipSettingsSave = false;
    editorSettingsSaveInFlight = true;
    const settings = savePersonal ? personalEditorSettingsPayload() : {};
    if (saveAuthorship) {
      settings.authorship_mode = authorshipMode;
      settings.colors_enabled = authorshipColorsEnabled;
      settings.wrap_enabled = wrapEnabled;
    }
    try {
      await adapter.saveEditorSettings(sessionHeaders(), settings);
      if (savePersonal) info.personal_editor_settings = true;
    } catch (error) {
      toast.danger(error.message, { title: "Could not save editor settings" });
    } finally {
      editorSettingsSaveInFlight = false;
      if (pendingPersonalSettingsSave || pendingAuthorshipSettingsSave) {
        clearTimeout(editorSettingsSaveTimer);
        editorSettingsSaveTimer = window.setTimeout(flushEditorSettingsSave, 250);
      }
    }
  }
  window.addEventListener("popstate", () => { const anchor = activeScrollAnchor(); lastRevealedLineHash = ""; lastRevealedHeadingHash = ""; uiState = readEditorState(); applyUi(); restoreScrollAnchor(anchor); requestAnimationFrame(() => { revealLinkedLine(); revealHeadingAnchor(); }); });
  window.addEventListener("hashchange", () => { lastRevealedLineHash = ""; lastRevealedHeadingHash = ""; updateLinkedLineHighlight(); if (activeView() === "edit" && uiState.mode === "markdown" && location.hash && !/^#L[1-9]\d*$/i.test(location.hash)) render(); requestAnimationFrame(() => { revealLinkedLine(); revealHeadingAnchor(); }); });
  preview.addEventListener("click", event => {
    const link = event.target instanceof Element ? event.target.closest('a[href^="#"]') : null;
    if (!link) return;
    const targetHash = link.getAttribute("href");
    let headingId;
    try { headingId = decodeURIComponent(targetHash.slice(1)); } catch { return; }
    if (![...preview.querySelectorAll("h1[id], h2[id], h3[id], h4[id], h5[id], h6[id]")].some(node => node.id === headingId)) return;
    event.preventDefault();
    if (location.hash !== targetHash) history.pushState(null, "", targetHash);
    lastRevealedHeadingHash = "";
    revealHeadingAnchor();
  });
  window.addEventListener("rustpad:urlchange", updateAddressLabel);
  gutter.addEventListener("click", async event => {
    const button = event.target.closest(".line-number-button[data-line]");
    if (!button || !lineLinksToggle.checked) return;
    const line = Number(button.dataset.line);
    try {
      await copyText(lineLink(currentShareUrl(uiState), line));
      gutter.querySelectorAll(".line-number-button.is-copied").forEach(item => item.classList.remove("is-copied"));
      button.classList.add("is-copied");
      setTimeout(() => button.classList.remove("is-copied"), 900);
      toast.success(`Link to line ${line} copied to the clipboard.`, { title: "Link copied" });
    } catch (error) {
      toast.danger(error.message, { title: "Could not copy line link" });
    }
  });
  async function copyCurrentLink() {
    try { await copyText(currentShareUrl(uiState)); toast.success("Note link copied to the clipboard.", { title: "Link copied" }); }
    catch (error) { toast.danger(error.message, { title: "Could not copy note link" }); }
  }
  document.querySelector("#copy-link").addEventListener("click", copyCurrentLink);
  const documentLinkCopy = document.querySelector("#document-link-copy");
  documentLinkCopy?.addEventListener("click", copyCurrentLink);
  documentLinkCopy?.addEventListener("keydown", event => {
    if (event.target instanceof Element && event.target.closest(".document-title--editing, input, textarea")) return;
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    copyCurrentLink();
  });
  favoriteToggle?.addEventListener("click", async () => {
    if (!accountSession || !adapter.favorite) return;
    const currentlyFavorite = favoriteToggle.getAttribute("aria-pressed") === "true";
    favoriteToggle.disabled = true;
    try {
      const result = await api("/api/auth/favorites", {
        method: currentlyFavorite ? "DELETE" : "PUT",
        body: JSON.stringify(adapter.favorite),
      });
      renderFavoriteButton(Boolean(result.favorite));
      toast.success(
        result.favorite
          ? t("favorites.added", {}, "Added to favorites.")
          : t("favorites.removed", {}, "Removed from favorites."),
        { title: t("favorites.title", {}, "Favorites") },
      );
    } catch (error) {
      toast.danger(error.message, { title: t("favorites.updateFailed", {}, "Could not update favorites") });
      await syncFavoriteButton();
    } finally {
      favoriteToggle.disabled = false;
    }
  });
  window.addEventListener("rustpad:session-change", event => {
    accountSession = event.detail?.session || null;
    void refreshMentionUsers();
    syncFavoriteButton();
  });
  window.addEventListener("rustpad:session-expired", () => {
    accountSession = null;
    void refreshMentionUsers();
    renderFavoriteButton(false);
  });

  function ensurePdfFormatButtons() {
    const menu = document.querySelector(".markdown-more-menu");
    if (!menu) return;
    const formats = [
      ["page-break", "editor.pageBreak", "Page break (PDF)"],
      ["pdf-header", "editor.pdfHeaderTag", "PDF header"],
      ["pdf-footer", "editor.pdfFooterTag", "PDF footer"],
      ["pdf-align-top", "editor.pdfAlignTopTag", "PDF align top"],
      ["pdf-align-center", "editor.pdfAlignCenterTag", "PDF align center"],
    ];
    const tocButton = menu.querySelector('[data-format="toc"]');
    let insertAfter = tocButton;
    for (const [format, key, fallback] of formats) {
      let button = menu.querySelector(`[data-format="${format}"]`);
      if (!button) {
        button = document.createElement("button");
        button.type = "button";
        button.dataset.format = format;
        button.dataset.i18n = key;
        button.textContent = t(key, {}, fallback);
        if (format === "page-break") {
          button.dataset.i18nTitle = "editor.pageBreakShortcut";
          button.title = t("editor.pageBreakShortcut", {}, "Page break (PDF) · Ctrl/Cmd+Enter");
        }
        if (insertAfter?.parentNode === menu) insertAfter.after(button);
        else menu.prepend(button);
      }
      insertAfter = button;
    }

    let separator = menu.querySelector(".markdown-more-separator");
    if (!separator) {
      separator = document.createElement("div");
      separator.className = "markdown-more-separator";
      separator.setAttribute("role", "separator");
      separator.setAttribute("aria-hidden", "true");
    }
    menu.append(separator);
    for (const [format] of formats) {
      const button = menu.querySelector(`[data-format="${format}"]`);
      if (button) menu.append(button);
    }
  }

  ensurePdfFormatButtons();
  let pendingPreviewFormatRange = null;
  document.querySelectorAll("[data-format]").forEach(button => {
    button.addEventListener("pointerdown", event => {
      pendingPreviewFormatRange = previewSelectionSourceRange();
      if (pendingPreviewFormatRange) event.preventDefault();
    });
    button.addEventListener("click", () => {
      const range = pendingPreviewFormatRange || previewSelectionSourceRange();
      pendingPreviewFormatRange = null;
      if (range) editor.setSelectionRange(range.start, range.end);
      applyFormat(editor, button.dataset.format);
      button.closest("details")?.removeAttribute("open");
    });
  });
  function handleHistoryShortcut(event) {
    const primary = event.ctrlKey || event.metaKey;
    if (!primary || event.altKey) return;
    const key = event.key.toLowerCase();
    const undo = key === "z" && !event.shiftKey;
    const redo = (key === "z" && event.shiftKey) || (key === "y" && !event.shiftKey);
    if (!undo && !redo) return;
    const target = event.target instanceof Element ? event.target : null;
    if (target?.closest('.preview-editable[contenteditable="true"]')) return;
    if (target && target !== editor && target.matches("input, textarea, select, [contenteditable='true']")) return;
    if (document.querySelector("dialog[open]") && target !== editor) return;
    event.preventDefault();
    event.stopPropagation();
    if (redo) editHistory.redo();
    else editHistory.undo();
  }
  document.addEventListener("keydown", handleHistoryShortcut, true);
  editor.addEventListener("beforeinput", event => {
    if (event.inputType !== "historyUndo" && event.inputType !== "historyRedo") return;
    event.preventDefault();
    if (event.inputType === "historyRedo") editHistory.redo();
    else editHistory.undo();
  });
  bindFormatShortcuts(editor);
  bindIndentationShortcuts(editor, { size: 2 });
  const pdfExportArgs = {
    button: document.querySelector("#export-pdf"),
    dialog: document.querySelector("#pdf-export-dialog"),
    form: document.querySelector("#pdf-export-form"),
    preview,
    title: () => document.querySelector("#document-title")?.textContent?.trim() || document.title,
  };
  let pdfExportBound = false;
  let pdfExportLoad = null;
  pdfExportArgs.button?.addEventListener("click", async event => {
    if (previewStale) {
      forcePreviewRender = true;
      render();
    }
    if (pdfExportBound) return;
    event.stopImmediatePropagation();
    pdfExportLoad ||= import("@rustpad/pdf-export").then(({ bindPdfExport }) => {
      bindPdfExport(pdfExportArgs);
      pdfExportBound = true;
    });
    try {
      await pdfExportLoad;
      if (!pdfExportArgs.dialog.open) pdfExportArgs.dialog.showModal();
    } catch (error) {
      pdfExportLoad = null;
      console.error("Failed to load PDF export", error);
      toast.danger(t("editor.pdfExportFailed", {}, "Could not prepare the PDF."), {
        title: t("editor.exportPdf", {}, "Export PDF"),
      });
    }
  });

  const emojiPickerArgs = {
    editor,
    details: document.querySelector("#emoji-picker"),
    search: document.querySelector("#emoji-search"),
    categories: document.querySelector("#emoji-categories"),
    grid: document.querySelector("#emoji-grid"),
    empty: document.querySelector("#emoji-empty"),
  };
  const emojiLoading = document.querySelector("#emoji-loading");
  const emojiLoadingText = document.querySelector("#emoji-loading-text");
  const emojiContent = document.querySelector("#emoji-content");
  let emojiPickerLoad = null;
  let emojiPickerBound = false;

  const setEmojiPickerState = state => {
    const failed = state === "error";
    const ready = state === "ready";
    emojiPickerArgs.details?.setAttribute("aria-busy", String(state === "loading"));
    if (emojiLoading) {
      emojiLoading.hidden = ready;
      emojiLoading.classList.toggle("is-error", failed);
      const spinner = emojiLoading.querySelector(".ui-spinner");
      if (spinner) spinner.hidden = failed;
    }
    if (emojiLoadingText) {
      emojiLoadingText.textContent = failed
        ? t("editor.emojiLoadFailed", {}, "Could not load emoji. Close and reopen the picker to retry.")
        : t("editor.emojiLoading", {}, "Loading emoji…");
    }
    if (emojiContent) emojiContent.hidden = !ready;
  };

  const loadEmojiPicker = async () => {
    if (emojiPickerBound) {
      setEmojiPickerState("ready");
      return;
    }
    if (emojiPickerLoad) return emojiPickerLoad;
    setEmojiPickerState("loading");
    emojiPickerLoad = import("@rustpad/emoji-picker").then(({ bindEmojiPicker }) => {
      bindEmojiPicker(emojiPickerArgs);
      emojiPickerBound = true;
      setEmojiPickerState("ready");
    }).catch(error => {
      emojiPickerLoad = null;
      setEmojiPickerState("error");
      throw error;
    });
    return emojiPickerLoad;
  };
  emojiPickerArgs.details?.addEventListener("toggle", () => {
    if (!emojiPickerArgs.details.open) return;
    void loadEmojiPicker().catch(error => console.error("Failed to load emoji picker", error));
  });
  document.querySelector("#shortcuts-button").addEventListener("click", () => document.querySelector("#shortcuts-dialog").showModal());
  document.querySelector("#close-shortcuts").addEventListener("click", () => document.querySelector("#shortcuts-dialog").close());

  preview.addEventListener("click", event => {
    const target = event.target.closest(".preview-editable");
    if (!target || event.target.closest("a, button, input, img")) return;
    const selection = window.getSelection();
    if (selection && !selection.isCollapsed) return;
    const offset = previewCaretOffset(target);
    activatePreviewEdit(target, offset);
  });
  preview.addEventListener("change", event => {
    const checkbox = event.target.closest(".task-checkbox");
    if (!checkbox || checkbox.disabled) return;
    if (!canEditDocument()) {
      checkbox.checked = !checkbox.checked;
      saveState.textContent = "Read only";
      return;
    }
    const lineIndex = Number(checkbox.dataset.sourceLine) - 1;
    const lines = editor.value.split("\n");
    if (lineIndex < 0 || lineIndex >= lines.length) return;
    pendingPreviewViewport = capturePreviewViewport(checkbox);
    lines[lineIndex] = lines[lineIndex].replace(/^(\s*[-*+]\s+\[)[ xX](\])/, `$1${checkbox.checked ? "x" : " "}$2`);
    editor.value = lines.join("\n");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  });
  preview.addEventListener("focusin", event => {
    const target = previewEditingHost(event.target);
    if (!target) return;
    target.dataset.originalHtml = target.innerHTML;
    target.dataset.originalValue = markdownFromPreview(target);
  });
  preview.addEventListener("beforeinput", event => {
    if (!previewEditingHost(event.target)) return;
    if (event.inputType === "insertParagraph" || event.inputType === "insertLineBreak") event.preventDefault();
  });
  preview.addEventListener("keydown", event => {
    const target = previewEditingHost(event.target);
    if (!target) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      if (target.dataset.rawSourceEdit === "true") {
        cancelledPreviewEdits.add(target);
        render();
      } else editRawPreviewLine(target);
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      event.stopPropagation();
      if (event.altKey) insertPreviewLineBreak(target);
      else target.blur();
      return;
    }
    if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      if (movePreviewCaret(target, event.key === "ArrowUp" ? -1 : 1)) event.preventDefault();
    }
  });
  preview.addEventListener("blur", event => {
    const target = previewEditingHost(event.target);
    if (!target) return;
    if (cancelledPreviewEdits.has(target)) {
      cancelledPreviewEdits.delete(target);
      return;
    }
    commitPreviewEdit(target);
  }, { capture: true });

  document.addEventListener("keydown", event => {
    if (document.activeElement?.closest?.('.preview-editable[contenteditable="true"]')) return;
    const range = previewSelectionSourceRange();
    if (!range) return;
    if (event.key === "Backspace" || event.key === "Delete") {
      event.preventDefault();
      deletePreviewSelection();
      return;
    }
    const format = previewShortcutFormat(event);
    if (!format) return;
    event.preventDefault();
    editor.setSelectionRange(range.start, range.end);
    applyFormat(editor, format);
  });
  document.addEventListener("cut", event => {
    const range = previewSelectionSourceRange();
    if (!range) return;
    event.preventDefault();
    event.clipboardData?.setData("text/plain", window.getSelection()?.toString() || "");
    deletePreviewSelection();
  });
  const publishPageButton = document.querySelector("#publish-page");
  const pageSettings = document.querySelector(".page-settings");
  const setPagePasswordForm = document.querySelector("#set-page-password-form");
  const setPagePasswordInput = document.querySelector("#set-page-password");
  const setPagePasswordError = document.querySelector("#set-page-password-error");
  const setPagePasswordLabel = document.querySelector("#set-page-password-label");
  const setPagePasswordHelp = document.querySelector("#set-page-password-help");
  const pagePasswordRequirement = document.querySelector("#page-password-requirement");
  function updatePageControls() {
    const passwordProtected = Boolean(info?.protected);
    const workspacePassword = adapter.passwordScope === "workspace";
    const canSetPassword = !passwordProtected && Boolean(adapter.setPassword) && Boolean(info?.can_set_password);
    if (!passwordProtected) {
      publicPageEnabled.checked = false;
      unprotectPublicPage.checked = false;
    }
    const requirementText = workspacePassword
      ? "Access to page options requires a password-protected workspace."
      : "Access to page options requires a password-protected note.";
    if (pagePasswordRequirement) {
      pagePasswordRequirement.textContent = canSetPassword
        ? `Set a ${workspacePassword ? "workspace" : "note"} password here to enable Page publishing.`
        : requirementText;
      pagePasswordRequirement.hidden = passwordProtected;
    }
    if (setPagePasswordLabel) setPagePasswordLabel.textContent = workspacePassword ? "Workspace password" : "Note password";
    if (setPagePasswordHelp) setPagePasswordHelp.textContent = workspacePassword
      ? "At least 8 characters. It protects the workspace and all notes."
      : "At least 8 characters. It also protects editing access.";
    setPagePasswordForm.hidden = !canSetPassword;
    const enabled = passwordProtected && publicPageEnabled.checked;
    publicPageEnabled.disabled = !passwordProtected;
    publishPageButton.disabled = !enabled;
    publicTaskUpdates.disabled = !enabled;
    unprotectPublicPage.disabled = !enabled;
    pageSettings?.querySelector("summary")?.setAttribute(
      "aria-disabled",
      "false",
    );
    pageSettings?.classList.toggle("is-enabled", enabled);
    pageSettings?.classList.toggle("needs-password", canSetPassword);
    pageSettings?.querySelector("summary")?.setAttribute(
      "title",
      !passwordProtected
        ? canSetPassword
          ? "Set a password before enabling the published page"
          : requirementText
        : enabled
          ? "Published page enabled"
          : "Published page disabled",
    );
  }
  pageSettings?.addEventListener("toggle", () => {
    if (pageSettings.open && !setPagePasswordForm.hidden) {
      requestAnimationFrame(() => setPagePasswordInput.focus());
    }
  });
  document.addEventListener("pointerdown", event => {
    const target = event.target instanceof Element ? event.target : null;
    if (pageSettings?.open && !target?.closest(".page-settings")) pageSettings.open = false;
    if (mobileConnectionDetails?.open && (!target || !mobileConnectionDetails.contains(target))) mobileConnectionDetails.open = false;
  }, { passive: true });
  document.addEventListener("keydown", event => {
    if (event.key === "Escape" && pageSettings?.open) pageSettings.open = false;
    if (event.key === "Escape" && mobileConnectionDetails?.open) mobileConnectionDetails.open = false;
  });
  setPagePasswordForm?.addEventListener("submit", async event => {
    event.preventDefault();
    if (!adapter.setPassword) return;
    const passwordValue = setPagePasswordInput.value;
    setPagePasswordError.textContent = "";
    if (passwordValue.length < 8) {
      setPagePasswordError.textContent = "Password must contain at least 8 characters.";
      return;
    }
    const submit = setPagePasswordForm.querySelector('button[type="submit"]');
    submit.disabled = true;
    try {
      await adapter.setPassword(passwordValue, collaborationClientId);
      const access = await adapter.requestAccess(passwordValue);
      setAccessToken(adapter.access.kind, adapter.access.key, access.granted);
      accessToken = getAccessToken(adapter.access.kind, adapter.access.key) || shareToken;
      password = "";
      setPagePasswordInput.value = "";
      await loadNoteInfo();
      void syncFavoriteButton();
      resourceUnlocked = false;
      socket?.stop();
      loadFiles();
      connect();
      toast.success("Password protection is enabled. Publishing options are now available.", { title: "Protection enabled" });
      pageSettings.open = true;
      requestAnimationFrame(() => publicPageEnabled.focus());
    } catch (error) {
      setPagePasswordError.textContent = error.message;
      toast.danger(error.message, { title: "Could not set password" });
    } finally {
      submit.disabled = false;
      updatePageControls();
    }
  });
  const savePublicOptions = async () => adapter.publish(accessToken, publicTaskUpdates.checked, unprotectPublicPage.checked, publicPageEnabled.checked);
  publicPageEnabled.addEventListener("change", async () => {
    const previous = !publicPageEnabled.checked;
    updatePageControls();
    publicPageEnabled.disabled = true;
    try {
      await savePublicOptions();
      if (publicPageEnabled.checked) toast.success("The published page is now available.", { title: "Publishing enabled" });
      else toast.info("The published page is no longer available.", { title: "Publishing disabled" });
    }
    catch (error) { publicPageEnabled.checked = previous; updatePageControls(); toast.danger(error.message, { title: "Could not update publishing" }); }
    finally { publicPageEnabled.disabled = false; }
  });
  publicTaskUpdates.addEventListener("change", async () => { publicTaskUpdates.disabled = true; try { await savePublicOptions(); toast.info(publicTaskUpdates.checked ? "Visitors can now update public tasks." : "Visitors can no longer update public tasks.", { title: publicTaskUpdates.checked ? "Task updates enabled" : "Task updates disabled" }); } catch (error) { publicTaskUpdates.checked = !publicTaskUpdates.checked; toast.danger(error.message, { title: "Could not update task permissions" }); } finally { updatePageControls(); } });
  unprotectPublicPage.addEventListener("change", async () => { unprotectPublicPage.disabled = true; try { await savePublicOptions(); if (unprotectPublicPage.checked) toast.warning("The published page can now be opened without the resource password.", { title: "Public page unprotected", duration: 6500 }); else toast.success("Password protection is required again for the published page.", { title: "Public page protected" }); } catch (error) { unprotectPublicPage.checked = !unprotectPublicPage.checked; toast.danger(error.message, { title: "Could not update page protection" }); } finally { updatePageControls(); } });
  publishPageButton.addEventListener("click", async () => { if (!publicPageEnabled.checked) return; try { const result = await savePublicOptions(); if (!result.url) throw new Error("The published page is disabled."); const url = new URL(result.url, location.origin).href; await copyText(url); toast.success("Published page link copied to the clipboard.", { title: "Page link copied" }); window.open(url, "_blank", "noopener"); } catch (error) { toast.danger(error.message, { title: "Could not open published page" }); } });
  roomDetails.addEventListener("toggle", () => { if (roomDetails.open) { clearUnread(); chatInput.focus(); if ("Notification" in window && Notification.permission === "default") Notification.requestPermission().catch(() => { }); } else if (roomDetails.classList.contains("is-mobile-open")) { setMobileChatOpen(false); } });
  document.addEventListener("visibilitychange", () => { if (!document.hidden && roomDetails.open) clearUnread(); });
  chatForm.addEventListener("submit", event => { event.preventDefault(); const text = chatInput.value.trim(); if (!text || !socket) return; socket.chat(text); chatInput.value = ""; chatInput.focus(); });
  if (!chatMessages.children.length) { const empty = document.createElement("p"); empty.className = "chat-empty"; empty.textContent = t("editor.noMessages", {}, "No messages yet"); chatMessages.append(empty); }
  currentUser.addEventListener("click", () => {
    if (typeof userColorPicker.showPicker === "function") userColorPicker.showPicker();
    else userColorPicker.click();
  });
  async function saveUserColor(color) {
    noteColor = color;
    if (getAuthToken()) {
      try { await adapter.saveColor(accountHeaders(), noteColor); } catch (error) { toast.danger(error.message, { title: "Could not save editor color" }); await loadNoteInfo(); return; }
    } else {
      writeGuestColor(noteColor);
      toast.success("This color will be used for the current tab.", { title: "Editor color saved" });
    }
    const replacement = currentOwner();
    authorship = replaceAuthorshipOwner(authorship, owner => ownerName(owner) === nickname, replacement, editor.value.length);
    updateCurrentUser(); render();
    socket?.setColor(noteColor);
    if (socket && canEditDocument()) queueOwnerReplacement(nickname, replacement);
  }
  userColorPicker.addEventListener("change", () => saveUserColor(userColorPicker.value));
  mobileColorPicker?.addEventListener("change", () => saveUserColor(mobileColorPicker.value));
  useGlobalColorButton.addEventListener("click", async () => {
    if (getAuthToken()) {
      try { await adapter.saveColor(accountHeaders(), null); } catch (error) { toast.danger(error.message, { title: "Could not restore profile color" }); return; }
    }
    noteColor = "";
    if (!getAuthToken()) writeGuestColor("");
    const replacement = currentOwner();
    authorship = replaceAuthorshipOwner(authorship, owner => ownerName(owner) === nickname, replacement, editor.value.length);
    updateCurrentUser(); render();
    socket?.setColor(currentUserColor() || null);
    if (socket && canEditDocument()) queueOwnerReplacement(nickname, replacement);
    toast.info("The global profile color is active again.", { title: "Profile color restored" });
  });
  editor.addEventListener("keydown", continueIndentation);
  let editorScrollFrame = 0;
  editor.addEventListener("scroll", () => {
    if (editorScrollFrame) return;
    editorScrollFrame = requestAnimationFrame(() => {
      editorScrollFrame = 0;
      syncEditorLayers();
      syncPreviewScroll();
    });
  });
  editor.addEventListener("input", event => {
    if (!canEditDocument() && !applyingRemote) {
      applyCollaborativeView({ resetHistory: true });
      saveState.textContent = "Read only";
      return;
    }
    const previous = previousContent;
    const nextContent = editor.value;
    authorship = adoptCurrentOwnerAliases(authorship, previous.length);
    authorship = replaceAuthorshipOwner(authorship, owner => ownerName(owner) === nickname, currentOwner(), previous.length);
    authorship = applyAuthorshipEdit(authorship, previous, nextContent, currentOwner());
    previousContent = nextContent;
    if (!applyingRemote && !applyingHistory) lastLocalInputAt = performance.now();
    scheduleDocumentRender();
    if (applyingRemote || applyingHistory) return;
    queueCollaborativeOperation(operationFromEdit(previous, nextContent, authorship));
    editHistory.record(event.inputType || "");
    scheduleDocumentSave();
  });
  passwordDialog.addEventListener("cancel", event => {
    if (info?.protected && !resourceUnlocked) {
      event.preventDefault();
      document.querySelector("#open-password")?.focus();
    }
  });
  document.querySelector("#password-form").addEventListener("submit", async e => { e.preventDefault(); try { password = document.querySelector("#open-password").value; const result = await adapter.requestAccess(password); setAccessToken(adapter.access.kind, adapter.access.key, result.granted); accessToken = getAccessToken(adapter.access.kind, adapter.access.key); password = ""; document.querySelector("#open-password").value = ""; document.querySelector("#password-error").textContent = ""; await loadNoteInfo(); applyNoteInfo(); applyUi({ write: true, replace: true }); void syncFavoriteButton(); loadFiles(); connect(); toast.success("Editing access has been unlocked.", { title: "Note unlocked" }); } catch (error) { document.querySelector("#password-error").textContent = error.message; toast.danger(error.message, { title: "Could not unlock note" }); } });
  const historyPanel = document.querySelector("#history-panel");
  const historyList = document.querySelector("#history-list");
  let historyRevisions = [];
  let historyView = "list";
  let historyArchiveYear = null;
  let historyArchiveDay = null;

  function parseHistoryDate(value) {
    const raw = String(value ?? "").trim();
    let normalized = raw;
    if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?[+-]\d{2}$/.test(normalized)) normalized = normalized.replace(" ", "T") + ":00";
    else if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?[+-]\d{2}:\d{2}$/.test(normalized)) normalized = normalized.replace(" ", "T");
    else if (/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?$/.test(normalized)) normalized = normalized.replace(" ", "T") + "Z";
    const date = new Date(normalized);
    return Number.isNaN(date.getTime()) ? null : date;
  }

  function historyRevisionCard(revision, compact = false) {
    const emptyNote = t("editor.historyEmptyNote", {}, "Empty note");
    const snippet = escapeHtml(revision.content.trim().split("\n").slice(0, compact ? 2 : 3).join(" · ").slice(0, compact ? 110 : 150) || emptyNote);
    const author = revision.author || t("editor.historyUnknownAuthor", {}, "Unknown author");
    return `<article class="revision${compact ? " revision--compact" : ""}" data-history-revision="${revision.id}"><span class="revision__marker" style="--owner:${colorFor(author)}"></span><div><div class="revision__meta"><strong>${escapeHtml(author)}</strong><time>${formatDate(revision.created_at)}</time></div><p class="revision__snippet">${snippet}</p><button type="button" data-preview="${revision.id}">${escapeHtml(t("common.preview", {}, "Preview"))}</button><button type="button" data-revision="${revision.id}">${escapeHtml(t("editor.historyRestore", {}, "Restore"))}</button><div class="revision__preview" hidden></div></div></article>`;
  }

  function renderHistoryListView() {
    historyList.classList.remove("history-list--archive");
    historyList.innerHTML = historyRevisions.length
      ? historyRevisions.map(revision => historyRevisionCard(revision)).join("")
      : `<p class="empty">${escapeHtml(t("editor.historyEmpty", {}, "No history yet."))}</p>`;
  }

  function dayKey(date) {
    const year = date.getFullYear();
    const month = String(date.getMonth() + 1).padStart(2, "0");
    const day = String(date.getDate()).padStart(2, "0");
    return `${year}-${month}-${day}`;
  }

  function renderHistoryArchiveView() {
    historyList.classList.add("history-list--archive");
    const dated = historyRevisions
      .map(revision => ({ revision, date: parseHistoryDate(revision.created_at) }))
      .filter(item => item.date);
    if (!dated.length) {
      historyList.innerHTML = historyRevisions.length
        ? `<p class="empty">${escapeHtml(t("editor.historyArchiveInvalidDates", {}, "Archive view needs valid revision timestamps."))}</p>`
        : `<p class="empty">${escapeHtml(t("editor.historyEmpty", {}, "No history yet."))}</p>`;
      return;
    }

    const years = [...new Set(dated.map(item => item.date.getFullYear()))].sort((a, b) => b - a);
    if (!historyArchiveYear || !years.includes(historyArchiveYear)) historyArchiveYear = years[0];
    const yearItems = dated.filter(item => item.date.getFullYear() === historyArchiveYear);
    const monthCounts = Array.from({ length: 12 }, () => 0);
    const byDay = new Map();
    yearItems.forEach(item => {
      monthCounts[item.date.getMonth()] += 1;
      const key = dayKey(item.date);
      if (!byDay.has(key)) byDay.set(key, []);
      byDay.get(key).push(item.revision);
    });
    const maxMonthCount = Math.max(1, ...monthCounts);
    const months = Array.from({ length: 12 }, (_, month) => month);
    const locale = getLocale();
    const monthNames = new Intl.DateTimeFormat(locale, { month: "short" });
    const monthNamesLong = new Intl.DateTimeFormat(locale, { month: "long" });
    const weekdayNames = Array.from({ length: 7 }, (_, index) =>
      new Intl.DateTimeFormat(locale, { weekday: "narrow" }).format(new Date(2024, 0, 1 + index))
    );
    const yearButtons = years.map(year => `<button type="button" data-history-year="${year}" class="${year === historyArchiveYear ? "active" : ""}" aria-pressed="${year === historyArchiveYear}">${year}</button>`).join("");
    const histogram = months.map(month => {
      const count = monthCounts[month];
      const height = count ? Math.max(12, Math.round((count / maxMonthCount) * 72)) : 3;
      const revisionLabel = tp("editor.historyRevisionCount", count, {}, "{count} revisions");
      return `<div class="history-archive__bar-cell" title="${escapeHtml(monthNamesLong.format(new Date(historyArchiveYear, month, 1)))}: ${escapeHtml(revisionLabel)}"><span class="history-archive__bar" style="--history-bar-height:${height}px"></span><small>${escapeHtml(monthNames.format(new Date(historyArchiveYear, month, 1)))}</small></div>`;
    }).join("");

    const calendars = months.filter(month => monthCounts[month] > 0).map(month => {
      const first = new Date(historyArchiveYear, month, 1);
      const daysInMonth = new Date(historyArchiveYear, month + 1, 0).getDate();
      const mondayOffset = (first.getDay() + 6) % 7;
      const blanks = Array.from({ length: mondayOffset }, () => '<span class="history-calendar__blank"></span>').join("");
      let days = "";
      for (let day = 1; day <= daysInMonth; day++) {
        const key = `${historyArchiveYear}-${String(month + 1).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
        const revisions = byDay.get(key) || [];
        const active = historyArchiveDay === key;
        const revisionLabel = tp("editor.historyRevisionCount", revisions.length, {}, "{count} revisions");
        days += revisions.length
          ? `<button type="button" class="history-calendar__day${active ? " active" : ""}" data-history-day="${key}" title="${escapeHtml(revisionLabel)}"><span>${day}</span><small>${revisions.length}</small></button>`
          : `<span class="history-calendar__day history-calendar__day--empty"><span>${day}</span></span>`;
      }
      const monthRevisionLabel = tp("editor.historyRevisionCount", monthCounts[month], {}, "{count} revisions");
      const weekdayHtml = weekdayNames.map(name => `<span>${escapeHtml(name)}</span>`).join("");
      return `<section class="history-calendar__month"><div class="history-calendar__month-head"><strong>${escapeHtml(monthNamesLong.format(first))}</strong><span>${escapeHtml(monthRevisionLabel)}</span></div><div class="history-calendar__weekdays">${weekdayHtml}</div><div class="history-calendar__days">${blanks}${days}</div></section>`;
    }).join("");

    const selected = historyArchiveDay && byDay.get(historyArchiveDay);
    const selectedHtml = selected?.length
      ? `<section class="history-archive__selected"><div class="history-archive__selected-head"><strong>${escapeHtml(historyArchiveDay)}</strong><span>${escapeHtml(tp("editor.historySavedVersionCount", selected.length, {}, "{count} saved versions"))}</span></div>${selected.map(revision => historyRevisionCard(revision, true)).join("")}</section>`
      : `<p class="history-archive__hint">${escapeHtml(t("editor.historyArchiveHint", {}, "Select a highlighted day to inspect saved versions."))}</p>`;

    historyList.innerHTML = `<div class="history-archive"><div class="history-archive__years" aria-label="${escapeHtml(t("editor.historyArchiveYear", {}, "Archive year"))}">${yearButtons}</div><div class="history-archive__histogram" aria-label="${escapeHtml(t("editor.historyArchiveActivity", {}, "Revision activity by month"))}">${histogram}</div><div class="history-calendar">${calendars}</div>${selectedHtml}</div>`;
  }

  function renderHistory() {
    document.querySelectorAll("[data-history-view]").forEach(button => {
      const active = button.dataset.historyView === historyView;
      button.classList.toggle("active", active);
      button.setAttribute("aria-pressed", String(active));
    });
    if (historyView === "archive") renderHistoryArchiveView();
    else renderHistoryListView();
  }

  document.querySelectorAll("[data-history-view]").forEach(button => button.addEventListener("click", () => {
    historyView = button.dataset.historyView === "archive" ? "archive" : "list";
    renderHistory();
  }));

  historyList.addEventListener("click", async event => {
    const yearButton = event.target.closest("[data-history-year]");
    if (yearButton) {
      historyArchiveYear = Number(yearButton.dataset.historyYear);
      historyArchiveDay = null;
      renderHistoryArchiveView();
      return;
    }
    const dayButton = event.target.closest("[data-history-day]");
    if (dayButton) {
      historyArchiveDay = dayButton.dataset.historyDay;
      renderHistoryArchiveView();
      return;
    }
    const previewButton = event.target.closest("[data-preview]");
    if (previewButton) {
      const revision = historyRevisions.find(item => String(item.id) === previewButton.dataset.preview);
      const previewNode = previewButton.closest(".revision")?.querySelector(".revision__preview");
      if (!revision || !previewNode) return;
      previewNode.hidden = !previewNode.hidden;
      previewNode.textContent = revision.content;
      return;
    }
    const restoreButton = event.target.closest("[data-revision]");
    if (!restoreButton) return;
    restoreButton.disabled = true;
    try {
      await adapter.restoreRevision(Number(restoreButton.dataset.revision), accessToken);
      toast.success("The selected revision is now the current version.", { title: "Version restored" });
      historyRevisions = await adapter.loadHistory(accessToken);
      renderHistory();
    } catch (error) {
      toast.danger(error.message, { title: "Could not restore version" });
      restoreButton.disabled = false;
    }
  });

  document.querySelector("#history-button").addEventListener("click", async () => {
    if (info?.protected && !resourceUnlocked) {
      if (!passwordDialog.open) passwordDialog.showModal();
      document.querySelector("#open-password")?.focus();
      return;
    }
    historyPanel.classList.add("open");
    historyPanel.setAttribute("aria-hidden", "false");
    document.body.classList.add("history-open");
    historyList.innerHTML = `<p class="empty">${escapeHtml(t("common.loading", {}, "Loading…"))}</p>`;
    try {
      historyRevisions = await adapter.loadHistory(accessToken);
      historyArchiveYear = null;
      historyArchiveDay = null;
      renderHistory();
    } catch (e) {
      historyList.innerHTML = `<p class="error">${escapeHtml(e.message)}</p>`;
      toast.danger(e.message, { title: t("editor.historyLoadFailed", {}, "Could not load version history") });
    }
  });
  document.querySelector("#close-history").addEventListener("click", () => {
    historyPanel.classList.remove("open");
    historyPanel.setAttribute("aria-hidden", "true");
    document.body.classList.remove("history-open");
  });

  const deleteNoteButton = document.querySelector("#delete-note"); if (deleteNoteButton && adapter.deleteNote) deleteNoteButton.addEventListener("click", async () => { try { await adapter.deleteNote(info, accessToken); } catch (error) { toast.danger(error.message, { title: "Could not delete note" }); } });
  initialize();
}
