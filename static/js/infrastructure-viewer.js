/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */
import { hydrateInfrastructureSvg, refreshInfrastructureViewport } from "@rustpad/infrastructure";

const diagram = document.querySelector(".infrastructure-diagram--standalone");
if (diagram) {
  diagram.querySelector("[data-infra-popout]")?.remove();
  delete diagram.dataset.infraWheelRatio;
  diagram.dataset.infraFit = "true";
  const close = document.createElement("button");
  close.type = "button";
  close.className = "infrastructure-diagram__tool";
  close.dataset.infraCloseWindow = "";
  close.textContent = diagram.dataset.infraCloseWindow || "Close window";
  close.setAttribute("aria-label", close.textContent);
  close.title = close.textContent;
  close.addEventListener("click", () => window.close());
  diagram.querySelector(".infrastructure-diagram__view-actions")?.append(close);
  hydrateInfrastructureSvg(diagram);
  const refresh = () => requestAnimationFrame(() => refreshInfrastructureViewport(diagram));
  window.addEventListener("resize", refresh, { passive: true });
  window.addEventListener("load", refresh, { once: true });
  if ("ResizeObserver" in window) new ResizeObserver(refresh).observe(diagram.querySelector(".infrastructure-diagram__graph"));
  refresh();
}
