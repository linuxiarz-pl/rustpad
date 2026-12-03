/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

import { EMOJI_SHORTCODES } from "@rustpad/emoji-shortcodes";
import { t } from "@rustpad/i18n";
import { parseImageAlias } from "@rustpad/image-alias";
import { renderInfrastructureBlock } from "@rustpad/infrastructure";

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#039;" }[c]));
}

const emoji = EMOJI_SHORTCODES;
let markdownFiles = new Map();
let markdownFileRoutes = new Map();
let markdownMentions = [];
let markdownMentionMatcher = null;
let markdownMentionLookup = new Map();

export function setMarkdownMentions(users) {
  const names = new Set();
  markdownMentions = (Array.isArray(users) ? users : []).flatMap(user => {
    const nickname = String(user?.nickname || "").trim();
    const key = nickname.toLocaleLowerCase();
    if (!nickname || names.has(key)) return [];
    names.add(key);
    const color = /^#[0-9a-f]{6}$/i.test(user?.color || "") ? user.color : defaultMentionColor(nickname);
    return [{ nickname, color }];
  }).sort((a, b) => b.nickname.length - a.nickname.length);
  markdownMentionLookup = new Map(markdownMentions.map(user => [escapeHtml(user.nickname).toLocaleLowerCase(), user]));
  markdownMentionMatcher = markdownMentions.length
    ? new RegExp(`(^|[^\\p{L}\\p{N}_@])@(${markdownMentions.map(user => escapeRegex(escapeHtml(user.nickname))).join("|")})(?![\\p{L}\\p{N}_-]|\\.[\\p{L}\\p{N}_-])`, "giu")
    : null;
}

function defaultMentionColor(name) {
  let hash = 0;
  for (const char of name) hash = (hash * 31 + char.charCodeAt(0)) % 360;
  return `hsl(${hash} 70% 62%)`;
}

function escapeRegex(value) { return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"); }

function highlightMentions(html) {
  if (!markdownMentionMatcher) return html;
  return html.split(/(<[^>]*>)/g).map(part => part.startsWith("<") ? part : part.replace(markdownMentionMatcher, (match, before, name) => {
    const user = markdownMentionLookup.get(name.toLocaleLowerCase());
    return user ? `${before}<span class="markdown-mention" style="--owner:${user.color}" title="${escapeHtml(user.nickname)}">@${escapeHtml(user.nickname)}</span>` : match;
  })).join("");
}

function attachmentRoute(value) {
  try {
    const path = new URL(String(value || ""), location.origin).pathname;
    return /^\/f\/[^/]+\/[^/]+$/.test(path) ? path : null;
  } catch {
    return null;
  }
}

function safeUrl(value) {
  let raw = String(value || "").trim();
  if (!raw || raw.startsWith("//")) return "#";
  if (raw.startsWith("#")) return escapeHtml(raw);
  const route = attachmentRoute(raw);
  if (route && markdownFileRoutes.has(route)) raw = markdownFileRoutes.get(route);
  try {
    const url = new URL(raw, location.origin);
    if (url.protocol === "mailto:") return escapeHtml(url.href);
    if (url.protocol !== "http:" && url.protocol !== "https:") return "#";
    return escapeHtml(url.href);
  } catch {
    return "#";
  }
}

function safeAttachmentUrl(file, { download = false } = {}) {
  let raw = String(file?.url || "").trim();
  const route = attachmentRoute(raw);
  if (route && markdownFileRoutes.has(route)) raw = markdownFileRoutes.get(route);
  try {
    const url = new URL(raw, location.origin);
    if (url.protocol !== "http:" && url.protocol !== "https:") return "#";
    if (download && route) url.searchParams.set("download", "1");
    return escapeHtml(url.href);
  } catch {
    return "#";
  }
}

function safeAttachmentPlaybackUrl(file) {
  return safeAttachmentUrl(file);
}

function safeAttachmentDownloadUrl(file) {
  return safeAttachmentUrl(file, { download: true });
}

function youtubeVideo(value) {
  const raw = String(value || "").trim();
  if (!raw || raw.startsWith("//")) return null;
  try {
    const url = new URL(raw, location.origin);
    if (url.protocol !== "http:" && url.protocol !== "https:") return null;
    const host = url.hostname.toLowerCase();
    let id = "";
    if (host === "youtu.be") {
      id = url.pathname.split("/").filter(Boolean)[0] || "";
    } else if (host === "youtube.com" || host.endsWith(".youtube.com") || host === "youtube-nocookie.com" || host.endsWith(".youtube-nocookie.com")) {
      if (url.pathname === "/watch") id = url.searchParams.get("v") || "";
      else {
        const match = url.pathname.match(/^\/(?:shorts|embed|live)\/([A-Za-z0-9_-]+)/);
        id = match?.[1] || "";
      }
    }
    return /^[A-Za-z0-9_-]{6,20}$/.test(id) ? { id, url: url.href } : null;
  } catch {
    return null;
  }
}

export function setMarkdownFiles(files) {
  const normalized = (Array.isArray(files) ? files : [])
    .filter(file => file && file.filename && file.url)
    .map(file => ({
      filename: String(file.filename),
      url: String(file.url),
      mimeType: String(file.mime_type || ""),
    }));
  markdownFiles = new Map(normalized.map(file => [file.filename, file]));
  markdownFileRoutes = new Map(normalized
    .map(file => [attachmentRoute(file.url), file.url])
    .filter(([route]) => route));
}

export function unresolvedMarkdownFileAliases(value) {
  const missing = new Set();
  const source = String(value || "").replace(/`[^`]*`/g, "");
  for (const match of source.matchAll(/\[(?:file|image|img|video)=([^,\]\s]+)(?:,[^\]]*)?\]/gi)) {
    if (!markdownFiles.has(match[1])) missing.add(match[1]);
  }
  return [...missing];
}

function inline(value) {
  const tokens = [];
  const stash = html => {
    const token = `\u0000T${tokens.length}\u0000`;
    tokens.push(html);
    return token;
  };
  let html = escapeHtml(value);

  html = html.replace(/`([^`]+)`/g, (_, code) => stash(`<code>${code}</code>`));
  html = html.replace(/\[(file|image|img|video)=([^,\]\s]+)(?:,([^\]]*))?\]/gi, (match, kind, filename, label) => {
    const normalizedKind = kind.toLowerCase();
    const file = markdownFiles.get(filename);
    if (!file) return match;
    if (normalizedKind === "file") {
      const text = String(label || filename).trim() || filename;
      return stash(`<a href="${safeAttachmentDownloadUrl(file)}" download="${escapeHtml(filename)}" target="_blank" rel="noopener noreferrer" referrerpolicy="no-referrer" data-file-alias="file" data-file-name="${escapeHtml(filename)}">${text}</a>`);
    }
    if (normalizedKind === "video") {
      if (!file.mimeType.startsWith("video/")) return match;
      const text = String(label || filename).trim() || filename;
      return stash(`<a href="${safeAttachmentPlaybackUrl(file)}" target="_blank" rel="noopener noreferrer" referrerpolicy="no-referrer" data-file-alias="video" data-file-name="${escapeHtml(filename)}">${text}</a>`);
    }
    if (!file.mimeType.startsWith("image/")) return match;

    const alias = parseImageAlias(match);
    if (!alias) return match;
    const alignment = alias.align || "left";
    const sized = alias.width && alias.height;
    const sizeClass = sized ? " markdown-alias-image--sized" : "";
    const style = sized
      ? ` style="--image-width:${alias.width}px;--image-height:${alias.height}px;--image-aspect:${alias.width} / ${alias.height}"`
      : "";
    return stash(`<span class="markdown-alias-image markdown-alias-image--${alignment}${sizeClass}" contenteditable="false" data-file-alias="image-container" data-file-name="${filename}" data-image-alias-source="${match}" data-image-align="${alias.align || ""}"${sized ? ` data-image-width="${alias.width}" data-image-height="${alias.height}"` : ""}${style}><img src="${safeUrl(file.url)}" alt="${alias.label}" loading="lazy" decoding="async" referrerpolicy="no-referrer" draggable="false" contenteditable="false" data-file-alias="image" data-file-name="${filename}"></span>`);
  });
  html = html.replace(/!\[([^\]]*)\]\(([^\s)]+)(?:\s+["']([^"']*)["'])?\)/g, (_, alt, url, title) => {
    const titleAttr = title ? ` title="${escapeHtml(title)}"` : "";
    return stash(`<img src="${safeUrl(url)}" alt="${alt}" loading="lazy" decoding="async" referrerpolicy="no-referrer" draggable="false" contenteditable="false"${titleAttr}>`);
  });
  html = html.replace(/\[([^\]]+)\]\(([^\s)]+)(?:\s+["']([^"']*)["'])?\)/g, (_, label, url, title) => {
    const titleAttr = title ? ` title="${escapeHtml(title)}"` : "";
    const navigationAttrs = String(url).trim().startsWith("#")
      ? ""
      : ' target="_blank" rel="noopener noreferrer" referrerpolicy="no-referrer"';
    return stash(`<a href="${safeUrl(url)}"${navigationAttrs}${titleAttr}>${label}</a>`);
  });
  html = html.replace(/\[\^([^\]\s]+)\]/g, (_, id) => stash(`<sup class="footnote-ref"><a href="#fn-${escapeHtml(id)}" id="fnref-${escapeHtml(id)}">?</a></sup>`));

  html = html
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/~~([^~]+)~~/g, "<s>$1</s>")
    .replace(/==([^=]+)==/g, "<mark>$1</mark>")
    .replace(/\*([^*]+)\*/g, "<em>$1</em>")
    .replace(/(?<!~)~([^~\n]+)~(?!~)/g, "<sub>$1</sub>")
    .replace(/\^([^^\n]+)\^/g, "<sup>$1</sup>")
    .replace(/:([a-z0-9_+-]+):/gi, (match, name) => emoji[name] || match);

  html = html.replace(/(^|[\s(])((?:https?:\/\/|mailto:)[^\s<]+)/gi, (match, prefix, url) => {
    const clean = url.replace(/[.,!?;:]+$/, "");
    const suffix = url.slice(clean.length);
    return `${prefix}${stash(`<a href="${safeUrl(clean)}" target="_blank" rel="noopener noreferrer" referrerpolicy="no-referrer">${clean}</a>`)}${suffix}`;
  });

  return highlightMentions(html).replace(/\u0000T(\d+)\u0000/g, (_, index) => tokens[Number(index)] || "");
}


const languageAliases = {
  js: "javascript", javascript: "javascript", jsx: "javascript",
  ts: "typescript", typescript: "typescript", tsx: "typescript",
  py: "python", python: "python",
  rb: "ruby", ruby: "ruby",
  rs: "rust", rust: "rust",
  php: "php",
  sh: "bash", shell: "bash", bash: "bash", zsh: "bash",
  c: "c", h: "c",
  cpp: "cpp", "c++": "cpp", cxx: "cpp", hpp: "cpp",
  cs: "csharp", "c#": "csharp", csharp: "csharp",
  java: "java", kotlin: "kotlin", kt: "kotlin",
  go: "go", golang: "go",
  swift: "swift", dart: "dart", scala: "scala",
  html: "html", htm: "html", xml: "xml", svg: "xml",
  css: "css", scss: "scss", sass: "scss", less: "less",
  json: "json", jsonc: "json", yaml: "yaml", yml: "yaml", toml: "ini", ini: "ini",
  sql: "sql", graphql: "graphql", gql: "graphql",
  md: "markdown", markdown: "markdown",
  dockerfile: "dockerfile", docker: "dockerfile",
  makefile: "makefile", make: "makefile",
  powershell: "powershell", ps1: "powershell",
  lua: "lua", perl: "perl", pl: "perl", r: "r", matlab: "matlab",
  nginx: "nginx", apache: "apache", diff: "diff", patch: "diff",
  text: "plaintext", txt: "plaintext", plaintext: "plaintext", none: "plaintext",
  mermaid: "mermaid", infra: "infra", infrastructure: "infra"
};

function normalizeLanguage(value) {
  const language = String(value || "").trim().toLowerCase();
  if (!language) return "";
  return languageAliases[language] || language.replace(/[^a-z0-9_-]/g, "");
}

const attrs = (line, editable = false, prefix = "", suffix = "", lineOffset = 0) => ` class="preview-source-line${editable ? " preview-editable" : ""}" data-source-line="${line + lineOffset + 1}"${editable ? ` data-source-prefix="${escapeHtml(prefix)}" data-source-suffix="${escapeHtml(suffix)}"` : ""}`;
const isPlainText = line => !/[`*_~^=\[\]<>|:#]/.test(line) && !/^\s*(?:[-+*>]|\d+\.)\s/.test(line);

function renderStandaloneMedia(line, sourceLine) {
  const videoAlias = String(line).trim().match(/^\[video=([^,\]\s]+)(?:,([^\]]*))?\]$/i);
  if (videoAlias) {
    const filename = videoAlias[1];
    const file = markdownFiles.get(filename);
    if (!file || !file.mimeType.startsWith("video/")) return null;
    const label = String(videoAlias[2] || filename).trim() || filename;
    const playbackUrl = safeAttachmentPlaybackUrl(file);
    const downloadUrl = safeAttachmentDownloadUrl(file);
    return `<div class="rustpad-media preview-source-line" data-source-line="${sourceLine}" contenteditable="false"><video class="rustpad-media__player" data-rustpad-player data-player-kind="video" controls playsinline preload="metadata" aria-label="${escapeHtml(label)}"><source src="${playbackUrl}" type="${escapeHtml(file.mimeType)}"></video><p class="rustpad-media__fallback" hidden>${escapeHtml(t("markdown.playbackUnavailable", {}, "Playback is unavailable."))} <a href="${downloadUrl}" download="${escapeHtml(filename)}">${escapeHtml(t("markdown.download", { label }, `Download ${label}`))}</a>.</p></div>`;
  }

  const trimmed = String(line).trim();
  const markdownLink = trimmed.match(/^\[([^\]]+)\]\(([^\s)]+)(?:\s+["'][^"']*["'])?\)$/);
  const candidate = markdownLink ? markdownLink[2] : trimmed;
  const youtube = youtubeVideo(candidate);
  if (!youtube) return null;
  const title = markdownLink?.[1]?.trim() || t("markdown.youtubeVideo", {}, "YouTube video");
  return `<div class="rustpad-media preview-source-line" data-source-line="${sourceLine}" contenteditable="false"><div class="rustpad-media__player" data-rustpad-player data-player-kind="youtube" data-video-id="${escapeHtml(youtube.id)}" data-player-title="${escapeHtml(title)}"><p class="rustpad-media__fallback"><a href="${safeUrl(youtube.url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(t("markdown.open", { title }, `Open ${title}`))}</a></p></div></div>`;
}

function listLine(line) {
  const match = line.match(/^(\s*)([-*+]|(\d+)\.)\s+(?:\[([ xX~])\]\s+)?(.+)$/);
  if (!match) return null;
  const indent = match[1].replace(/\t/g, "    ").length;
  return {
    indent,
    whitespace: match[1],
    type: match[3] ? "ol" : "ul",
    number: match[3] ? Number(match[3]) : null,
    checked: match[4] == null ? null : match[4].toLowerCase() === "x",
    cancelled: match[4] === "~",
    text: match[5],
    marker: match[3] ? `${match[3]}. ` : `${match[2]} `
  };
}

function renderList(lines, start, lineOffset = 0, baseIndent = null, forcedType = null, depth = 0) {
  const first = listLine(lines[start]);
  if (!first) return null;
  const indent = baseIndent == null ? first.indent : baseIndent;
  const type = forcedType || first.type;
  let index = start;
  let body = "";
  let hasTask = false;

  while (index < lines.length) {
    const item = listLine(lines[index]);
    if (!item || item.indent < indent || item.indent !== indent || item.type !== type) break;

    const sourceLine = index + lineOffset + 1;
    const prefix = `${item.whitespace}${item.marker}${item.checked == null ? "" : `[${item.cancelled ? "~" : item.checked ? "x" : " "}] `}`;
    const valueAttr = "";
    const taskClass = item.checked == null ? "" : ` task-list-item${item.cancelled ? " task-list-item--cancelled" : ""}`;
    hasTask ||= item.checked != null;
    const gutterOffset = `${(depth + 1) * 1.75}em`;
    body += `<li class="preview-source-line list-source-line${taskClass}" data-source-line="${sourceLine}"${valueAttr} style="--list-gutter-offset:${gutterOffset}">`;
    if (item.checked != null) {
      body += `<input type="checkbox" class="task-checkbox" data-source-line="${sourceLine}"${item.checked ? " checked" : ""}${item.cancelled ? " disabled aria-label=\"Cancelled task\"" : ""}>`;
    }
    body += `<span class="preview-editable list-item-content" data-source-line="${sourceLine}" data-source-prefix="${escapeHtml(prefix)}">${inline(item.text)}</span>`;
    index++;

    while (index < lines.length) {
      const nested = listLine(lines[index]);
      if (!nested || nested.indent <= indent) break;
      const rendered = renderList(lines, index, lineOffset, nested.indent, nested.type, depth + 1);
      if (!rendered) break;
      body += rendered.html;
      index = rendered.end;
    }
    body += `</li>`;
  }

  const classAttr = hasTask ? ` class="contains-task-items"` : "";
  const startAttr = type === "ol" && first.number !== 1 ? ` start="${first.number}"` : "";
  return { html: `<${type}${startAttr}${classAttr}>${body}</${type}>`, end: index };
}

function splitTableRow(line) {
  let value = line.trim();
  if (value.startsWith("|")) value = value.slice(1);
  if (value.endsWith("|")) value = value.slice(0, -1);
  return value.split("|").map(cell => cell.trim().replace(/&#124;/g, "|"));
}

function tableDelimiter(line) {
  const cells = splitTableRow(line);
  if (!cells.length || !cells.every(cell => /^:?-{3,}:?$/.test(cell))) return null;
  return cells.map(cell => cell.startsWith(":") && cell.endsWith(":") ? "center" : cell.endsWith(":") ? "right" : "left");
}

function headingSlug(value) {
  return String(value)
    .replace(/\{#[A-Za-z][\w:.-]*\}\s*$/, "")
    .replace(/[`*_~^=<>]/g, "")
    .replace(/:([a-z0-9_+-]+):/gi, "$1")
    .toLowerCase().trim()
    .replace(/[^a-z0-9\u00c0-\u024f\u1e00-\u1eff]+/g, "-")
    .replace(/^-+|-+$/g, "") || "section";
}

function collectHeadings(lines) {
  const used = new Map();
  const headings = [];
  let fence = null;
  lines.forEach((line, index) => {
    const fenceMatch = line.match(/^\s*(```+|~~~+)/);
    if (fenceMatch) {
      if (!fence) fence = fenceMatch[1];
      else if (fenceMatch[1][0] === fence[0] && fenceMatch[1].length >= fence.length) fence = null;
      return;
    }
    if (fence) return;
    const match = line.match(/^\s{0,4}(#{1,6})\s+(.+?)(?:\s+\{#([A-Za-z][\w:.-]*)\})?\s*$/);
    if (!match) return;
    const base = match[3] || headingSlug(match[2]);
    const count = used.get(base) || 0;
    used.set(base, count + 1);
    const id = count ? `${base}-${count + 1}` : base;
    headings.push({ level: match[1].length, text: match[2], id, index });
  });
  return headings;
}

function tableOfContentsTree(headings) {
  const roots = [];
  const stack = [];

  headings.forEach(item => {
    while (stack.length && item.level <= stack[stack.length - 1].level) stack.pop();
    const node = { ...item, children: [] };
    const parent = stack[stack.length - 1];
    (parent ? parent.children : roots).push(node);
    stack.push(node);
  });

  return roots;
}

function renderTableOfContentsList(nodes) {
  if (!nodes.length) return "";
  return `<ul>${nodes.map(node => `<li class="toc-level-${node.level}"><a href="#${escapeHtml(node.id)}">${inline(node.text)}</a>${renderTableOfContentsList(node.children)}</li>`).join("")}</ul>`;
}


function firstRenderedTextRect(element) {
  const walker = document.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let node;
  while ((node = walker.nextNode())) {
    const match = node.nodeValue?.match(/\S/);
    if (!match) continue;
    const range = document.createRange();
    const codePoint = node.nodeValue.codePointAt(match.index);
    const characterLength = codePoint > 0xffff ? 2 : 1;
    range.setStart(node, match.index);
    range.setEnd(node, match.index + characterLength);
    const rect = range.getClientRects()[0];
    range.detach?.();
    if (rect?.width || rect?.height) return rect;
  }
  return null;
}

export function alignPreviewLineNumbers(root) {
  if (!root) return;
  const styles = getComputedStyle(root);
  const targetLeft = parseFloat(styles.paddingLeft || "0") - 50;
  const rootLeft = root.getBoundingClientRect().left;
  const positions = [];
  // Finish all geometry reads before writing CSS properties. Interleaved
  // reads and writes force a full layout for each source line in Chromium.
  root.querySelectorAll(".preview-source-line").forEach(line => {
    const lineRect = line.getBoundingClientRect();
    const lineLeft = lineRect.left - rootLeft + root.scrollLeft;
    const textRect = firstRenderedTextRect(line);
    const lineStyles = getComputedStyle(line);
    const gutterStyles = getComputedStyle(line, "::before");
    const gutterLineHeight = parseFloat(gutterStyles.lineHeight) || parseFloat(gutterStyles.fontSize) || 0;
    const textLineHeight = textRect?.height || 0;
    const borderTop = parseFloat(lineStyles.borderTopWidth) || 0;
    const textTop = textRect ? textRect.top - lineRect.top - borderTop : 0;
    positions.push({
      line,
      left: `${targetLeft - lineLeft}px`,
      top: `${Math.max(0, textTop + (textLineHeight - gutterLineHeight) / 2)}px`,
    });
  });
  for (const position of positions) {
    position.line.style.setProperty("--preview-line-left", position.left);
    position.line.style.setProperty("--preview-line-top", position.top);
  }
}

function stripFenceIndent(line, columns) {
  let removed = 0, index = 0;
  while (index < line.length && removed < columns) {
    if (line[index] === " ") { removed++; index++; }
    else if (line[index] === "\t" && removed + 4 <= columns) { removed += 4; index++; }
    else break;
  }
  return line.slice(index);
}

export function renderMarkdown(source, lineOffset = 0, documentHeadings = null) {
  let html = "", inCode = false, fence = "", fenceIndent = 0, language = "", codeLineStart = null, code = [], codeStart = 0;
  const lines = String(source).split("\n");
  const headings = documentHeadings || collectHeadings(lines).map(item => ({ ...item, index: item.index + lineOffset }));
  const headingByLine = new Map(headings.map(item => [item.index - lineOffset, item]));
  const footnotes = new Map();

  for (let i = 0; i < lines.length; i++) {
    const match = lines[i].match(/^\[\^([^\]\s]+)\]:\s*(.*)$/);
    if (!match) continue;
    const body = [match[2]];
    let j = i + 1;
    while (j < lines.length && /^(?: {4}|\t)/.test(lines[j])) {
      body.push(lines[j].replace(/^(?: {4}|\t)/, ""));
      lines[j] = "";
      j++;
    }
    footnotes.set(match[1], body.join("\n"));
    lines[i] = "";
  }

  const closeList = () => { };
  const closeCode = () => {
    const body = escapeHtml(code.join("\n"));
    const lang = normalizeLanguage(language);
    const indentStyle = fenceIndent > 0 ? ` style="margin-left:${fenceIndent}ch"` : "";
    if (lang === "mermaid") {
      html += `<div class="mermaid preview-source-line" data-source-line="${codeStart + lineOffset + 1}"${indentStyle}>${body}</div>`;
    } else if (lang === "infra") {
      const diagram = renderInfrastructureBlock(code.join("\n"), codeStart + lineOffset + 1, t);
      html += fenceIndent > 0 ? `<div style="margin-left:${fenceIndent}ch">${diagram}</div>` : diagram;
    } else if (codeLineStart !== null) {
      const numbered = body.split("\n").map((line, index) => `<span class="code-line" data-line="${codeLineStart + index}">${line || " "}</span>`).join("");
      const languageClass = lang ? ` class="language-${escapeHtml(lang)}"` : "";
      html += `<pre${attrs(codeStart, false, "", "", lineOffset).replace(' class="', ' class="code-with-lines ')}${indentStyle}><code${languageClass}>${numbered}</code></pre>`;
    } else {
      const languageClass = lang ? ` class="language-${escapeHtml(lang)}"` : "";
      html += `<pre${attrs(codeStart, false, "", "", lineOffset)}${indentStyle}><code${languageClass}>${body}</code></pre>`;
    }
    code = []; language = ""; codeLineStart = null; fence = ""; fenceIndent = 0;
  };

  for (let index = 0; index < lines.length; index++) {
    const line = lines[index];
    const fenceMatch = line.match(/^([ \t]*)(`{3,}|~{3,})[ \t]*([^\s]*)[ \t]*$/);
    if (fenceMatch) {
      const marker = fenceMatch[2];
      if (inCode && marker[0] === fence[0] && marker.length >= fence.length && !fenceMatch[3]) {
        closeCode();
        inCode = false;
        continue;
      }
      if (!inCode) {
        closeList();
        fence = marker;
        fenceIndent = fenceMatch[1].replace(/\t/g, "    ").length;
        const info = fenceMatch[3] || "";
        // ```rust=, ```python=101, ```= and ```=101 enable line numbers.
        const numbered = info.match(/^(.*?)=(\d*)$/);
        language = numbered ? numbered[1] : info;
        codeLineStart = numbered ? Number(numbered[2] || 1) : null;
        codeStart = index;
        inCode = true;
        continue;
      }
    }
    if (inCode) { code.push(stripFenceIndent(line, fenceIndent)); continue; }

    const standaloneMedia = renderStandaloneMedia(line, index + lineOffset + 1);
    if (standaloneMedia) {
      closeList();
      html += standaloneMedia;
      continue;
    }

    const delimiter = index + 1 < lines.length ? tableDelimiter(lines[index + 1]) : null;
    if (line.includes("|") && delimiter) {
      closeList();
      const headers = splitTableRow(line);
      html += `<div class="table-wrap preview-source-line" data-source-line="${index + lineOffset + 1}"><table><thead><tr>`;
      headers.forEach((cell, i) => html += `<th class="preview-editable" data-source-line="${index + lineOffset + 1}" data-table-cell="${i}" style="text-align:${delimiter[i] || "left"}">${inline(cell)}</th>`);
      html += `</tr></thead><tbody>`;
      index += 2;
      while (index < lines.length && lines[index].includes("|") && lines[index].trim()) {
        const cells = splitTableRow(lines[index]);
        html += `<tr>`;
        headers.forEach((_, i) => html += `<td class="preview-editable" data-source-line="${index + lineOffset + 1}" data-table-cell="${i}" style="text-align:${delimiter[i] || "left"}">${inline(cells[i] || "")}</td>`);
        html += `</tr>`;
        index++;
      }
      html += `</tbody></table></div>`;
      index--;
      continue;
    }

    if (/^<details>\s*$/i.test(line.trim())) {
      closeList();
      let end = index + 1;
      while (end < lines.length && !/^<\/details>\s*$/i.test(lines[end].trim())) end++;
      if (end < lines.length) {
        let bodyStart = index + 1;
        let summary = t("markdown.details", {}, "Details");
        while (bodyStart < end && !lines[bodyStart].trim()) bodyStart++;
        if (bodyStart < end) {
          const summaryMatch = lines[bodyStart].trim().match(/^<summary>([\s\S]*?)<\/summary>$/i);
          if (summaryMatch) { summary = summaryMatch[1].trim() || t("markdown.details", {}, "Details"); bodyStart++; }
        }
        while (bodyStart < end && !lines[bodyStart].trim()) bodyStart++;
        const body = lines.slice(bodyStart, end).join("\n");
        html += `<details class="markdown-details preview-source-line" data-source-line="${index + lineOffset + 1}" data-source-end-line="${end + lineOffset + 1}"><summary>${inline(summary)}</summary><div class="markdown-details__content">${renderMarkdown(body, lineOffset + bodyStart, headings)}</div></details>`;
        index = end;
        continue;
      }
    }

    if (/^\s*\[TOC\]\s*$/i.test(line)) {
      closeList();
      const tocHeadings = headings.filter(item => item.index > index + lineOffset);
      if (tocHeadings.length) {
        html += `<nav class="markdown-toc preview-source-line" data-source-line="${index + lineOffset + 1}" aria-label="${escapeHtml(t("markdown.toc", {}, "Table of contents"))}">${renderTableOfContentsList(tableOfContentsTree(tocHeadings))}</nav>`;
      }
      continue;
    }

    const alertStart = line.match(/^\s*:::(success|info|warning|danger)\s*$/i);
    if (alertStart) {
      closeList();
      let end = index + 1;
      while (end < lines.length && !/^\s*:::\s*$/.test(lines[end])) end++;
      if (end < lines.length) {
        const type = alertStart[1].toLowerCase();
        const body = lines.slice(index + 1, end).join("\n");
        html += `<aside class="markdown-alert markdown-alert--${type}" role="note">${renderMarkdown(body, lineOffset + index + 1, headings)}</aside>`;
        index = end;
        continue;
      }
    }

    const heading = line.match(/^\s{0,4}(#{1,6})\s+(.+?)(?:\s+\{#([A-Za-z][\w:.-]*)\})?\s*$/);
    const listItem = listLine(line);
    const quote = line.match(/^>\s?(.*)$/);

    if (listItem) {
      const rendered = renderList(lines, index, lineOffset, listItem.indent, listItem.type);
      html += rendered.html;
      index = rendered.end - 1;
    } else if (quote) {
      closeList();
      let quoteBody = "";
      let quoteIndex = index;
      while (quoteIndex < lines.length) {
        const quoteLine = lines[quoteIndex].match(/^>\s?(.*)$/);
        if (!quoteLine) break;
        const prefix = lines[quoteIndex].startsWith("> ") ? "> " : ">";
        const lineAttrs = attrs(quoteIndex, true, prefix, "", lineOffset)
          .replace(' class="', ' class="markdown-quote-line ');
        quoteBody += `<div${lineAttrs}>${quoteLine[1] ? inline(quoteLine[1]) : "<br>"}</div>`;
        quoteIndex++;
      }
      html += `<blockquote class="markdown-quote-group">${quoteBody}</blockquote>`;
      index = quoteIndex - 1;
    } else if (heading) {
      closeList();
      const n = heading[1].length;
      const resolved = headingByLine.get(index);
      const id = resolved?.id || heading[3] || headingSlug(heading[2]);
      const suffix = heading[3] ? ` {#${heading[3]}}` : "";
      const permalinkLabel = t("markdown.headingPermalink", {}, "Link to heading");
      const permalink = `<a class="heading-permalink" href="#${encodeURIComponent(id)}" aria-label="${escapeHtml(permalinkLabel)}" title="${escapeHtml(permalinkLabel)}" contenteditable="false">#</a>`;
      html += `<h${n} id="${escapeHtml(id)}"${attrs(index, true, `${heading[1]} `, suffix, lineOffset)}>${inline(heading[2])}${permalink}</h${n}>`;
    } else {
      closeList();
      const definition = index + 1 < lines.length && /^:\s+/.test(lines[index + 1]);
      if (line.trim() && definition) {
        html += `<dl${attrs(index, false, "", "", lineOffset)}><dt>${inline(line)}</dt>`;
        while (index + 1 < lines.length && /^:\s+/.test(lines[index + 1])) {
          index++;
          html += `<dd data-source-line="${index + lineOffset + 1}">${inline(lines[index].replace(/^:\s+/, ""))}</dd>`;
        }
        html += `</dl>`;
      } else if (/^\[(?:PDF_PAGEBREAK|PAGEBREAK)\]$/i.test(line.trim())) html += `<hr${attrs(index, false, "", "", lineOffset).replace(' class="', ' class="page-break-marker ')} data-page-break="true">`;
      else {
        const pdfDirective = line.trim().match(/^\[PDF_(HEADER|FOOTER|ALIGN_TOP|ALIGN_CENTER)\]$/i);
        if (pdfDirective) {
          html += `<div class="pdf-layout-marker preview-source-line" data-pdf-directive="${pdfDirective[1].toLowerCase()}" data-source-line="${index + lineOffset + 1}" aria-hidden="true"></div>`;
        } else if (/^---+$/.test(line.trim())) html += `<hr${attrs(index, false, "", "", lineOffset)}>`;
        else if (line.trim()) html += `<p${attrs(index, true, "", "", lineOffset)}>${inline(line)}</p>`;
        else html += `<div${attrs(index, true, "", "", lineOffset)}><br></div>`;
      }
    }
  }

  closeList();
  if (inCode) closeCode();

  if (footnotes.size) {
    html = html.replace(/<sup class="footnote-ref"><a href="#fn-([^"]+)" id="fnref-\1">\?<\/a><\/sup>/g, (_, id) => {
      const order = [...footnotes.keys()].indexOf(id) + 1;
      return `<sup class="footnote-ref"><a href="#fn-${id}" id="fnref-${id}">${order || "?"}</a></sup>`;
    });
    html += `<section class="footnotes"><hr><ol>`;
    for (const [id, body] of footnotes) {
      html += `<li id="fn-${escapeHtml(id)}">${body.split("\n").map(part => inline(part)).join("<br>")} <a class="footnote-backref" href="#fnref-${escapeHtml(id)}" aria-label="Back to reference">↩</a></li>`;
    }
    html += `</ol></section>`;
  }
  return html;
}
