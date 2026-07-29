/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

function selection(editor) {
  return { start: editor.selectionStart, end: editor.selectionEnd };
}

function toggleWrap(editor, before, after = before, placeholder = "tekst") {
  let { start, end } = selection(editor);
  const value = editor.value;
  const selected = value.slice(start, end);

  if (start >= before.length && value.slice(start - before.length, start) === before && value.slice(end, end + after.length) === after) {
    editor.setRangeText(selected, start - before.length, end + after.length, "select");
    return;
  }
  if (selected.includes("\n") && !before.includes("\n") && !after.includes("\n")) {
    const lines = selected.split("\n");
    const nonEmpty = lines.filter(line => line.length > 0);
    const allWrapped = nonEmpty.length > 0 && nonEmpty.every(line => line.startsWith(before) && line.endsWith(after) && line.length >= before.length + after.length);
    const replacement = lines.map(line => {
      if (!line) return line;
      return allWrapped ? line.slice(before.length, line.length - after.length) : `${before}${line}${after}`;
    }).join("\n");
    editor.setRangeText(replacement, start, end, "select");
    return;
  }

  if (selected.startsWith(before) && selected.endsWith(after) && selected.length >= before.length + after.length) {
    editor.setRangeText(selected.slice(before.length, -after.length), start, end, "select");
    return;
  }

  const text = selected || placeholder;
  editor.setRangeText(before + text + after, start, end, "select");
  if (!selected) editor.setSelectionRange(start + before.length, start + before.length + text.length);
}

function togglePrefix(editor, prefixFactory) {
  const { start, end } = selection(editor);
  const lineStart = editor.value.lastIndexOf("\n", start - 1) + 1;
  const selected = editor.value.slice(lineStart, end);
  const lines = selected.split("\n");
  const prefixes = lines.map((_, index) => typeof prefixFactory === "function" ? prefixFactory(index) : prefixFactory);
  const allPrefixed = lines.every((line, index) => line.startsWith(prefixes[index]));
  const replacement = lines.map((line, index) => allPrefixed ? line.slice(prefixes[index].length) : prefixes[index] + line).join("\n");
  editor.setRangeText(replacement, lineStart, end, "select");
}

export function applyFormat(editor, format) {
  if (format === "bold") toggleWrap(editor, "**");
  if (format === "italic") toggleWrap(editor, "*");
  if (format === "strike") toggleWrap(editor, "~~");
  if (format === "heading" || format === "heading2") togglePrefix(editor, "## ");
  if (format === "heading1") togglePrefix(editor, "# ");
  if (format === "heading3") togglePrefix(editor, "### ");
  if (format === "heading4") togglePrefix(editor, "#### ");
  if (format === "bullet") togglePrefix(editor, "- ");
  if (format === "number") togglePrefix(editor, index => `${index + 1}. `);
  if (format === "task") togglePrefix(editor, "- [ ] ");
  if (format === "quote") togglePrefix(editor, "> ");
  if (format === "link") toggleWrap(editor, "[", "](https://)", "description");
  if (format === "inline-code") toggleWrap(editor, "`", "`", "code");
  if (format === "highlight") toggleWrap(editor, "==", "==", "important");
  if (format === "subscript") toggleWrap(editor, "~", "~", "2");
  if (format === "superscript") toggleWrap(editor, "^", "^", "2");
  if (format === "codeblock") toggleWrap(editor, "```text\n", "\n```", "code");
  if (format === "codeblock-lines") toggleWrap(editor, "```text=\n", "\n```", "code");
  if (format === "mermaid") toggleWrap(editor, "```mermaid\n", "\n```", "graph TD\n  A[Start] --> B[End]");
  if (format === "details") toggleWrap(editor, "<details>\n<summary>Click me</summary>\n\n", "\n</details>", "Content");
  if (format === "toc") {
    const { start, end } = selection(editor);
    const selected = editor.value.slice(start, end);
    editor.setRangeText(selected || "[TOC]", start, end, selected ? "select" : "end");
  }
  if (format.startsWith("alert-")) {
    const type = format.slice("alert-".length);
    toggleWrap(editor, `:::${type}\n`, "\n:::", "Alert content");
  }
  if (format === "table") toggleWrap(editor, "| Column 1 | Column 2 |\n| --- | --- |\n| ", " | value |", "value");
  if (format === "footnote") toggleWrap(editor, "", "[^1]\n\n[^1]: Footnote text", "Text with footnote");
  if (format === "definition") toggleWrap(editor, "", "\n: Definition", "Term");
  if (format === "horizontal-rule") toggleWrap(editor, "\n---\n", "", "");
  editor.focus();
  editor.dispatchEvent(new Event("input", { bubbles: true }));
}

export function bindFormatShortcuts(editor) {
  editor.addEventListener("keydown", event => {
    const primary = event.ctrlKey || event.metaKey;
    let format = null;
    if (primary && !event.shiftKey && event.key.toLowerCase() === "z") return; // native textarea undo
    if (primary && !event.shiftKey && event.key.toLowerCase() === "b") format = "bold";
    else if (primary && !event.shiftKey && event.key.toLowerCase() === "i") format = "italic";
    else if (primary && event.shiftKey && event.key.toLowerCase() === "x") format = "strike";
    else if (primary && !event.shiftKey && event.key.toLowerCase() === "k") format = "link";
    else if (primary && event.shiftKey && event.key === "7") format = "number";
    else if (primary && event.shiftKey && event.key === "8") format = "bullet";
    else if (primary && event.shiftKey && event.key === "9") format = "task";
    else if (event.altKey && /^[1-4]$/.test(event.key)) format = `heading${event.key}`;
    if (!format) return;
    event.preventDefault();
    applyFormat(editor, format);
  });
}
