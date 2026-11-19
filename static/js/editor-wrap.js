/*
 * Copyright (C) 2026 Mateusz Gruszczynski @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Soft wrapping changes visual rows, not Markdown source line numbers.
 * Measure visual row heights with the same font and wrapping rules as the textarea.
 */

const BATCH_SIZE = 512;

export function sourceLineAtOffset(lineTops, offset, lineHeight = 20) {
  if (!lineTops || lineTops.length < 2) return Math.max(1, 1 + Math.max(0, offset) / lineHeight);
  const target = Math.max(0, offset);
  let low = 0, high = lineTops.length - 1;
  while (low < high) {
    const middle = (low + high + 1) >>> 1;
    if (lineTops[middle] <= target) low = middle;
    else high = middle - 1;
  }
  const index = Math.min(low, lineTops.length - 2);
  const height = Math.max(1, lineTops[index + 1] - lineTops[index]);
  return index + 1 + Math.max(0, Math.min(1, (target - lineTops[index]) / height));
}

export function offsetAtSourceLine(lineTops, sourceLine, lineHeight = 20) {
  const line = Math.max(1, Number(sourceLine) || 1);
  if (!lineTops || lineTops.length < 2) return (line - 1) * lineHeight;
  const index = Math.max(0, Math.min(lineTops.length - 2, Math.floor(line - 1)));
  const fraction = Math.max(0, Math.min(1, line - index - 1));
  return lineTops[index] + fraction * (lineTops[index + 1] - lineTops[index]);
}

export function createEditorWrapLayout(editor) {
  let cachedContent = null;
  let cachedSignature = '';
  let cachedTops = null;
  let cachedStarts = null;
  let cachedHeights = null;
  const mirror = document.createElement('div');
  mirror.className = 'editor-wrap-measure';
  mirror.setAttribute('aria-hidden', 'true');
  mirror.style.cssText = 'position:fixed;top:0;left:-100000px;height:auto;visibility:hidden;pointer-events:none;box-sizing:content-box;white-space:pre-wrap;overflow-wrap:anywhere;word-break:normal;tab-size:4;';

  function invalidate() {
    cachedContent = null;
    cachedSignature = '';
    cachedTops = null;
    cachedStarts = null;
    cachedHeights = null;
  }

  function sourceLineText(source, offsets, i) {
    const end = i + 1 < offsets.length ? offsets[i + 1] - 1 : source.length;
    return source.slice(offsets[i], end);
  }

  function measure(content, starts, style, lineHeight) {
    const width = editor.clientWidth - (parseFloat(style.paddingLeft) || 0) - (parseFloat(style.paddingRight) || 0);
    if (width <= 0) return null;
    const signature = [width, lineHeight, style.fontFamily, style.fontSize, style.fontWeight,
      style.fontStyle, style.letterSpacing, style.wordSpacing, style.tabSize, style.fontStretch].join('|');
    if (cachedContent === content && cachedSignature === signature && cachedTops?.length === starts.length + 1) return cachedTops;

    mirror.style.width = `${width}px`;
    mirror.style.fontFamily = style.fontFamily;
    mirror.style.fontSize = style.fontSize;
    mirror.style.fontWeight = style.fontWeight;
    mirror.style.fontStyle = style.fontStyle;
    mirror.style.fontStretch = style.fontStretch;
    mirror.style.lineHeight = `${lineHeight}px`;
    mirror.style.letterSpacing = style.letterSpacing;
    mirror.style.wordSpacing = style.wordSpacing;
    mirror.style.tabSize = style.tabSize;
    if (!mirror.isConnected) document.body.append(mirror);

    const heights = new Float64Array(starts.length);
    let firstChanged = 0, lastChanged = starts.length;
    if (cachedSignature === signature && cachedStarts && cachedHeights) {
      // Source lines are independent for soft wrapping. On ordinary typing,
      // remeasure only the changed lines and reuse unchanged prefix/suffix.
      const shared = Math.min(starts.length, cachedStarts.length);
      while (firstChanged < shared
        && sourceLineText(content, starts, firstChanged) === sourceLineText(cachedContent, cachedStarts, firstChanged)) {
        heights[firstChanged] = cachedHeights[firstChanged];
        firstChanged++;
      }
      let oldEnd = cachedStarts.length;
      while (lastChanged > firstChanged && oldEnd > firstChanged
        && sourceLineText(content, starts, lastChanged - 1) === sourceLineText(cachedContent, cachedStarts, oldEnd - 1)) {
        heights[--lastChanged] = cachedHeights[--oldEnd];
      }
    }
    for (let from = firstChanged; from < lastChanged; from += BATCH_SIZE) {
      const end = Math.min(from + BATCH_SIZE, lastChanged);
      const fragment = document.createDocumentFragment();
      for (let i = from; i < end; i++) {
        const row = document.createElement('div');
        row.textContent = sourceLineText(content, starts, i) || '\u200b';
        fragment.append(row);
      }
      mirror.replaceChildren(fragment);
      // Only the changed rows enter the DOM; batches bound the live node count.
      for (let i = from; i < end; i++) {
        const height = mirror.children[i - from].getBoundingClientRect().height;
        heights[i] = Math.max(1, Math.round(height / lineHeight)) * lineHeight;
      }
    }
    mirror.replaceChildren();
    const tops = new Float64Array(starts.length + 1);
    for (let i = 0; i < starts.length; i++) tops[i + 1] = tops[i] + heights[i];
    cachedContent = content;
    cachedSignature = signature;
    cachedTops = tops;
    cachedStarts = starts;
    cachedHeights = heights;
    return tops;
  }

  return { measure, invalidate };
}
