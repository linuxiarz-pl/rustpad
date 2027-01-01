/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 * 
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

const MAX_GROUPS = 40;
const MAX_CONNECTIONS = 500;
const MAX_HOSTS_PER_GROUP = 400;
const MAX_TOTAL_HOSTS = 2000;
const LINK_CATEGORIES = ["traffic", "monitoring", "logging", "backup", "replication", "storage", "security", "management", "other"];
const DUAL_OPERATORS = new Set(["<->", "<-->", "<=>", "<==>", "<~>", "<-.->", "<..>"]);
const REVERSE_OPERATORS = new Set(["<-", "<--"]);
const BLOCKED_OPERATORS = new Set(["-x>", "--x"]);
const NO_DIRECTION_OPERATORS = new Set(["--", "---", "==", "===", "~~", "..", "-.-"]);
const MAX_LINES = 500;
const MAX_LINE_LENGTH = 800;

const TYPE_CLASSES = {
  network: "infraNetwork",
  proxy: "infraProxy",
  cache: "infraCache",
  app: "infraApp",
  database: "infraDatabase",
  storage: "infraStorage",
  monitoring: "infraMonitoring",
  logging: "infraLogging",
  backup: "infraBackup",
  security: "infraSecurity",
  messaging: "infraMessaging",
  dns: "infraDns",
  compute: "infraCompute",
  client: "infraClient",
  cloud: "infraCloud",
  external: "infraExternal",
  ci: "infraCi",
  identity: "infraIdentity",
  analytics: "infraAnalytics",
  other: "infraOther",
};

const NODE_STYLE = [
  "classDef infraNetwork fill:#dbeafe,stroke:#4775b5,color:#17365e,stroke-width:2px;",
  "classDef infraProxy fill:#e0e7ff,stroke:#6766b5,color:#2e3168,stroke-width:2px;",
  "classDef infraCache fill:#fef3c7,stroke:#c18c32,color:#68450e,stroke-width:2px;",
  "classDef infraApp fill:#dcfce7,stroke:#4b9968,color:#1a5132,stroke-width:2px;",
  "classDef infraDatabase fill:#f3e8ff,stroke:#9975c6,color:#4d2c75,stroke-width:2px;",
  "classDef infraStorage fill:#fce7f3,stroke:#bc74a0,color:#702d56,stroke-width:2px;",
  "classDef infraMonitoring fill:#cffafe,stroke:#0891b2,color:#164e63,stroke-width:2px;",
  "classDef infraLogging fill:#ffedd5,stroke:#c2410c,color:#7c2d12,stroke-width:2px;",
  "classDef infraBackup fill:#d1fae5,stroke:#059669,color:#064e3b,stroke-width:2px;",
  "classDef infraSecurity fill:#fee2e2,stroke:#dc2626,color:#7f1d1d,stroke-width:2px;",
  "classDef infraMessaging fill:#ede9fe,stroke:#7c3aed,color:#4c1d95,stroke-width:2px;",
  "classDef infraDns fill:#e0f2fe,stroke:#0284c7,color:#075985,stroke-width:2px;",
  "classDef infraCompute fill:#f1f5f9,stroke:#475569,color:#1e293b,stroke-width:2px;",
  "classDef infraClient fill:#e0f7fa,stroke:#00838f,color:#134e4a,stroke-width:2px;",
  "classDef infraCloud fill:#dbeafe,stroke:#2563eb,color:#1e40af,stroke-width:2px;",
  "classDef infraExternal fill:#fef9c3,stroke:#ca8a04,color:#713f12,stroke-width:2px;",
  "classDef infraCi fill:#d1fae5,stroke:#047857,color:#064e3b,stroke-width:2px;",
  "classDef infraIdentity fill:#fce7f3,stroke:#be185d,color:#831843,stroke-width:2px;",
  "classDef infraAnalytics fill:#ede9fe,stroke:#7c3aed,color:#4c1d95,stroke-width:2px;",
  "classDef infraOther fill:#e5e7eb,stroke:#7d8695,color:#303a47,stroke-width:2px;",
];

const OPERATOR_VALUES = [
  "<-.->", "<-->", "<==>", "<..>", "<~>", "<=>", "<->", "-->", "==>",
  "-.->", "--x", "--o", "<--", "-x>", "-o>", "->", "<-", "=>", "~>",
  "..>", "---", "===", "-.-", "~~", "..", "--", "==",
];

const BARE_OPERATORS = new Set(["--", "---", "==", "===", "~~", "..", "-.-"]);
const EDGE_OPERATORS = new RegExp(OPERATOR_VALUES.map(value => {
  const escaped = value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  return BARE_OPERATORS.has(value) ? `(?<=\\s)${escaped}(?=\\s)` : escaped;
}).join("|"));
const EDGE_SPLIT = new RegExp(`\\s*(${EDGE_OPERATORS.source})\\s*`);
const LINK_COLORS = Object.freeze({
  red: "#dc2626", green: "#16a34a", blue: "#2563eb", yellow: "#ca8a04",
  orange: "#ea580c", purple: "#9333ea", cyan: "#0891b2", teal: "#0d9488",
  gray: "#64748b", grey: "#64748b", pink: "#db2777", black: "#111827",
});
const DIRECTION_VALUES = { horizontal: "LR", vertical: "TB", responsive: "AUTO", auto: "AUTO" };
const DENSITY_PROFILES = Object.freeze({
  tight: Object.freeze({ nodeSpacing: 12, rankSpacing: 20, padding: 3, diagramPadding: 5, minNodeWidth: 0, fontSize: 12 }),
  normal: Object.freeze({ nodeSpacing: 30, rankSpacing: 38, padding: 9, diagramPadding: 12, minNodeWidth: 0, fontSize: 14 }),
  loose: Object.freeze({ nodeSpacing: 50, rankSpacing: 55, padding: 15, diagramPadding: 20, minNodeWidth: 0, fontSize: 16 }),
});
const DENSITY_VALUES = ["auto", ...Object.keys(DENSITY_PROFILES)];
const INFRA_ENGINE_VALUES = ["elk", "dagre"];
const FLOWCHART_DIRECTION = /(?:^|\n)flowchart (LR|RL|TB|BT)(?=\r?\n|$)/;

export function infrastructureMermaidDirection(source) {
  return String(source).match(FLOWCHART_DIRECTION)?.[1] || null;
}

export function replaceInfrastructureMermaidDirection(source, direction) {
  if (!["LR", "RL", "TB", "BT"].includes(direction)) return source;
  return String(source).replace(/(^|\n)flowchart (LR|RL|TB|BT)(?=\r?\n|$)/,
    (_match, leading) => `${leading}flowchart ${direction}`);
}

function parseLinkStyle(raw) {
  const style = {};
  if (!raw) return { style };
  for (const pair of raw.split(",")) {
    const match = pair.trim().match(/^([a-z-]+)\s*=\s*(.+)$/i);
    if (!match) return { error: "invalidLinkStyle" };
    const [, name, rawValue] = match;
    const key = name.toLowerCase();
    const value = rawValue.trim().toLowerCase();
    if (key === "color") {
      const color = LINK_COLORS[value] || (/^#[0-9a-f]{3}(?:[0-9a-f]{3})?$/i.test(value) ? value : null);
      if (!color || style.color) return { error: "invalidLinkStyle" };
      style.color = color;
    } else if (key === "width") {
      const width = Number(value);
      if (!/^[1-6]$/.test(value) || style.width) return { error: "invalidLinkStyle" };
      style.width = width;
    } else if (key === "line" || key === "pattern") {
      if (!["solid", "dashed", "dotted"].includes(value) || style.line) return { error: "invalidLinkStyle" };
      style.line = value;
    } else if (key === "type" || key === "category") {
      if (!LINK_CATEGORIES.includes(value) || style.category) return { error: "invalidLinkStyle" };
      style.category = value;
    } else return { error: "invalidLinkStyle" };
  }
  return { style };
}

function cleanKey(value) {
  return String(value).trim().toLocaleLowerCase();
}

function escapeHtml(value) {
  return String(value).replace(/[&<>"']/g, char => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[char]));
}

function mermaidLabel(value) {
  return String(value)
    .replace(/[\r\n]/g, " ")
    .replace(/["`|<>\\]/g, char => ({ '"': "'", "`": "'", "|": "/", "<": "‹", ">": "›", "\\": "/" }[char]))
    .replace(/[\[\]{}]/g, char => ({ "[": "(", "]": ")", "{": "(", "}": ")" }[char]))
    .replace(/&/g, "&amp;");
}

function roleType(name) {
  const normalized = cleanKey(name);
  if (/browser|klient|client|desktop|mobile|użytkownik|users?/.test(normalized)) return "client";
  if (/jenkins|github.?action|gitlab.?runner|build.?agent|deploy|ci\/cd|pipeline/.test(normalized)) return "ci";
  if (/data.?lake|warehouse|bigquery|clickhouse|spark|databricks|etl|analytics/.test(normalized)) return "analytics";
  if (/keycloak|openldap|sso|identity|active.?directory|oauth/.test(normalized)) return "identity";
  if (/external|partner|internet|outside|3rd.?party|zewnętr/.test(normalized)) return "external";
  if (/aws|azure|gcp|vpc|cloud|region/.test(normalized)) return "cloud";
  if (/prometheus|grafana|zabbix|nagios|icinga|checkmk|monitor|alertmanager|observab|metryk|telemetr/.test(normalized)) return "monitoring";
  if (/syslog|graylog|loki|elastic|opensearch|logstash|fluent|vector|logow|logg|kibana/.test(normalized)) return "logging";
  if (/backup|borg|restic|veeam|snapshot|kopia|archiw/.test(normalized)) return "backup";
  if (/waf|vault|bastion|iam|auth|keycloak|ids|ips|secret|security|bezpiecze/.test(normalized)) return "security";
  if (/rabbitmq|kafka|nats|pulsar|queue|kolejk|broker|mqtt/.test(normalized)) return "messaging";
  if (/dns|bind|powerdns|coredns/.test(normalized)) return "dns";
  if (/kubernetes|k8s|docker|proxmox|hypervisor|vmware|cluster|nomad|worker|container/.test(normalized)) return "compute";
  if (/lvs|load.?balanc|balanser|vip|firewall|router|edge|sieć|network/.test(normalized)) return "network";
  if (/haproxy|nginx|proxy|traefik|ssl|ingress/.test(normalized)) return "proxy";
  if (/varnish|redis|memcache|memcached|cache|valkey/.test(normalized)) return "cache";
  if (/mysql|maria|postgres|database|^db\b|\bbaza\b|mongo|sql/.test(normalized)) return "database";
  if (/macierz|storage|netapp|ceph|\bsan\b|\bnas\b|nfs|minio|object.?store/.test(normalized)) return "storage";
  if (/app|aplik|backend|frontend|web|www|service|serwer|api/.test(normalized)) return "app";
  return "other";
}

function expandNumericRange(prefix, first, last, suffix) {
  const from = Number(first);
  const to = Number(last);
  if (!Number.isSafeInteger(from) || !Number.isSafeInteger(to) || to < from || to - from + 1 > MAX_HOSTS_PER_GROUP) return null;
  const width = first.startsWith("0") || last.startsWith("0") ? Math.max(first.length, last.length) : 0;
  return Array.from({ length: to - from + 1 }, (_, index) => `${prefix}${String(from + index).padStart(width, "0")}${suffix}`);
}

function expandHostExpression(input) {
  const text = input.trim();
  const brace = text.match(/^([^{}]*)\{(\d+)\.\.(\d+)\}([^{}]*)$/);
  if (brace) return expandNumericRange(brace[1], brace[2], brace[3], brace[4]);
  if (text.includes("{") || text.includes("}")) return null;

  const endpoints = text.match(/^(\S+)\s+-\s+(\S+)$/);
  if (endpoints) {
    const [left, right] = [endpoints[1], endpoints[2]];
    for (const match of left.matchAll(/\d+/g)) {
      const prefix = left.slice(0, match.index);
      const suffix = left.slice(match.index + match[0].length);
      if (!right.startsWith(prefix) || !right.endsWith(suffix)) continue;
      const last = right.slice(prefix.length, suffix ? right.length - suffix.length : right.length);
      if (!/^\d+$/.test(last)) continue;
      return expandNumericRange(prefix, match[0], last, suffix);
    }
    return null;
  }
  if (!text || /\s/.test(text) || /[<>"'`|\\]/.test(text)) return null;
  return [text];
}

function parseHosts(raw) {
  const text = raw.trim();
  const counted = text.match(/^(\d+)\s*[x×](?:\s+(.+))?$/i);
  const declared = counted ? Number(counted[1]) : null;
  if (declared !== null && (!Number.isSafeInteger(declared) || declared < 1 || declared > MAX_HOSTS_PER_GROUP)) {
    return { error: "tooManyHosts" };
  }
  const patterns = counted ? (counted[2] || "").trim() : text;
  if (!patterns) return declared === null ? { error: "missingHosts" } : { hosts: [], count: declared, patterns: [] };

  const hosts = [];
  const seen = new Set();
  const sources = patterns.split(",").map(item => item.trim());
  for (const source of sources) {
    const expanded = expandHostExpression(source);
    if (!expanded) return { error: "invalidRange", source };
    for (const host of expanded) {
      if (host.length > 200 || /[\x00-\x1f]/.test(host)) return { error: "invalidHost", source };
      if (seen.has(host)) return { error: "duplicateHost", source: host };
      seen.add(host);
      hosts.push(host);
      if (hosts.length > MAX_HOSTS_PER_GROUP) return { error: "tooManyHosts" };
    }
  }
  if (declared !== null && hosts.length !== declared) return { error: "countMismatch", expected: declared, actual: hosts.length };
  return { hosts, count: hosts.length, patterns: sources };
}

export function parseInfrastructure(source) {
  const groups = [];
  const links = [];
  const errors = [];
  let title = "";
  let direction = "LR";
  let view = "fit";
  let nodes = "auto";
  let engine = "elk";
  let density = "auto";
  let zoom = 100;
  let printHosts = false;
  let advancedServers = false;
  let advancedConnections = false;
  const lines = String(source ?? "").split(/\r?\n/);
  const byName = new Map();
  const addError = (line, code, extra = {}) => errors.push({ line, code, ...extra });

  if (lines.length > MAX_LINES) addError(MAX_LINES + 1, "tooManyLines");
  for (let index = 0; index < Math.min(lines.length, MAX_LINES); index++) {
    const lineNumber = index + 1;
    const line = lines[index].trim();
    if (!line || /^(#|\/\/|;)/.test(line)) continue;
    if (line.length > MAX_LINE_LENGTH) { addError(lineNumber, "longLine"); continue; }

    const directive = line.match(/^(title|tytuł|tytul|direction|kierunek|layout|uklad|układ|view|widok|node-size|engine|layout-engine|density|zoom|print-hosts|expand-hosts-in-print|advanced_servers|advanced_connections|advenced_servers|advenced_connections)\s*:\s*(.*)$/i);
    if (directive) {
      const key = directive[1].toLowerCase();
      const value = directive[2].trim();
      if (["title", "tytuł", "tytul"].includes(key)) {
        title = value.slice(0, 120);
        if (!value) addError(lineNumber, "missingTitle");
      } else if (["direction", "kierunek", "layout", "uklad", "układ"].includes(key)) {
        direction = DIRECTION_VALUES[value.toLowerCase()] || value.toUpperCase();
        if (!["LR", "RL", "TB", "BT", "AUTO"].includes(direction)) addError(lineNumber, "invalidDirection");
      } else if (["view", "widok"].includes(key)) {
        view = value.toLowerCase();
        if (!["fit", "scroll"].includes(view)) addError(lineNumber, "invalidView");
      } else if (key === "node-size") {
        nodes = value.toLowerCase();
        if (!["auto", "compact", "full"].includes(nodes)) addError(lineNumber, "invalidNodes");
      } else if (key === "engine" || key === "layout-engine") {
        const candidate = value.toLowerCase();
        if (!INFRA_ENGINE_VALUES.includes(candidate)) addError(lineNumber, "invalidEngine");
        else engine = candidate;
      } else if (key === "density") {
        density = value.toLowerCase();
        if (!DENSITY_VALUES.includes(density)) addError(lineNumber, "invalidDensity");
      } else if (key === "zoom") {
        const match = value.match(/^(\d{2,3})\s*%?$/);
        const percent = match ? Number(match[1]) : NaN;
        if (!Number.isInteger(percent) || percent < 40 || percent > 250 || percent % 5 !== 0) addError(lineNumber, "invalidZoom");
        else zoom = percent;
      } else if (["advanced_servers", "advenced_servers", "advanced_connections", "advenced_connections"].includes(key)) {
        if (!/^(yes|no|true|false|on|off|1|0)$/i.test(value)) addError(lineNumber, "invalidAdvancedOption");
        else if (key.endsWith("servers")) advancedServers = /^(yes|true|on|1)$/i.test(value);
        else advancedConnections = /^(yes|true|on|1)$/i.test(value);
      } else {
        if (!/^(yes|no|true|false|on|off|1|0)$/i.test(value)) addError(lineNumber, "invalidPrintHosts");
        else printHosts = /^(yes|true|on|1)$/i.test(value);
      }
      continue;
    }

    const firstOperator = EDGE_OPERATORS.exec(line);
    if (firstOperator && (line.indexOf(":") < 0 || firstOperator.index < line.indexOf(":"))) {
      let expression = line;
      let style = {};
      const styleMatch = expression.match(/\s+\[([^\[\]]+)\]\s*$/);
      if (styleMatch) {
        const parsed = parseLinkStyle(styleMatch[1]);
        if (parsed.error) { addError(lineNumber, parsed.error); continue; }
        style = parsed.style;
        expression = expression.slice(0, styleMatch.index).trim();
      }
      const split = expression.split(EDGE_SPLIT);
      if (split.length < 3 || split.length % 2 !== 1) { addError(lineNumber, "invalidConnection"); continue; }
      const last = split.length - 1;
      const labelled = split[last].match(/^(.+?)\s*:\s*(.*)$/);
      const label = labelled ? labelled[2].trim() : "";
      if (labelled) split[last] = labelled[1].trim();
      if (label.length > 80 || split.filter((_, i) => i % 2 === 0).some(part => !part.trim() || part.split(",").some(name => !name.trim()))) {
        addError(lineNumber, "invalidConnection"); continue;
      }
      for (let i = 1; i < split.length; i += 2) {
        const from = split[i - 1].split(",").map(item => item.trim());
        const to = split[i + 1].split(",").map(item => item.trim());
        if (links.length >= MAX_CONNECTIONS) { addError(lineNumber, "tooManyConnections"); break; }
        links.push({ from, to, kind: split[i], label: i === last - 1 ? label : "", style: i === last - 1 ? style : {}, line: lineNumber });
      }
      continue;
    }

    const definition = line.match(/^(.+?)\s*:\s*(.*)$/);
    if (!definition) { addError(lineNumber, "invalidLine"); continue; }
    const typed = definition[1].trim().match(/^(.*?)\s*\[([a-z]+)\]$/i);
    const name = (typed ? typed[1] : definition[1]).trim();
    const forcedType = typed?.[2].toLowerCase();
    if (!name || name.length > 80 || !/^[\p{L}\p{N} _().-]+$/u.test(name)) { addError(lineNumber, "invalidName"); continue; }
    if (forcedType && !Object.hasOwn(TYPE_CLASSES, forcedType)) { addError(lineNumber, "invalidType"); continue; }
    if (byName.has(cleanKey(name))) { addError(lineNumber, "duplicateGroup", { name }); continue; }
    if (groups.length >= MAX_GROUPS) { addError(lineNumber, "tooManyGroups"); continue; }
    const result = parseHosts(definition[2]);
    if (result.error) { addError(lineNumber, result.error, result); continue; }
    const currentCount = groups.reduce((sum, group) => sum + group.count, 0);
    if (currentCount + result.count > MAX_TOTAL_HOSTS) { addError(lineNumber, "tooManyTotalHosts"); continue; }
    const group = { name, type: forcedType || roleType(name), hosts: result.hosts, count: result.count, patterns: result.patterns };
    byName.set(cleanKey(name), groups.length);
    groups.push(group);
  }

  if (!groups.length && !errors.length) addError(1, "noGroups");
  const resolved = [];
  for (const link of links) {
    const resolve = names => {
      const indices = [];
      for (const name of names) {
        if (name === "*") {
          indices.push(...groups.map((_, index) => index));
        } else if (name.startsWith("@")) {
          const type = cleanKey(name.slice(1));
          if (!Object.hasOwn(TYPE_CLASSES, type)) { addError(link.line, "invalidSelector", { name }); continue; }
          const matches = groups.flatMap((group, index) => group.type === type ? [index] : []);
          if (!matches.length) addError(link.line, "emptySelector", { name });
          indices.push(...matches);
        } else {
          const index = byName.get(cleanKey(name));
          if (index === undefined) { addError(link.line, "unknownGroup", { name }); continue; }
          indices.push(index);
        }
      }
      return [...new Set(indices)];
    };
    const sources = resolve(link.from);
    const targets = resolve(link.to);
    for (const fromIndex of sources) for (const toIndex of targets) {
      if (fromIndex === toIndex && [...link.from, ...link.to].some(name => name === "*" || name.startsWith("@"))) continue;
      if (resolved.length >= MAX_CONNECTIONS) { addError(link.line, "tooManyConnections"); break; }
      resolved.push({ fromIndex, toIndex, kind: link.kind, label: link.label, style: link.style, line: link.line });
    }
  }
  return { title, direction, view, nodes, engine, density, zoom, printHosts, advancedServers, advancedConnections, groups, links: errors.length ? [] : resolved, errors };

}

export function infrastructureLinkCategory(link, groups = []) {
  if (link.style?.category) return link.style.category;
  if (BLOCKED_OPERATORS.has(link.kind)) return "security";
  const label = String(link.label || "").toLowerCase();
  if (/syslog|graylog|loki|logg|logow|logstash|fluent|journald/.test(label)) return "logging";
  if (/prometheus|metrics?|metryk|telemetr|snmp|zabbix|monitor/.test(label)) return "monitoring";
  if (/backup|snapshot|kopia|restic|borg|archiw/.test(label)) return "backup";
  if (/replicat|replik|sync|mirror/.test(label)) return "replication";
  if (/nfs|iscsi|smb|cifs|storage|mount|volume/.test(label)) return "storage";
  if (/auth|ldap|oauth|sso|tls|cert|firewall|security|vault/.test(label)) return "security";
  if (/ssh|ansible|deploy|admin|management|provision/.test(label)) return "management";
  const destination = groups[link.toIndex]?.type;
  if (destination === "monitoring") return "monitoring";
  if (destination === "logging") return "logging";
  if (destination === "backup") return "backup";
  if (destination === "storage") return "storage";
  if (destination === "security" || destination === "identity") return "security";
  if (destination === "ci") return "management";
  return "traffic";
}

export function infrastructureArcs(model, categories = null) {
  const chosen = categories && new Set(categories);
  const arcs = [];
  (model.links || []).forEach((link, index) => {
    if (BLOCKED_OPERATORS.has(link.kind)) return;
    if (chosen && !chosen.has(infrastructureLinkCategory(link, model.groups))) return;
    const backwards = REVERSE_OPERATORS.has(link.kind);
    const from = backwards ? link.toIndex : link.fromIndex;
    const to = backwards ? link.fromIndex : link.toIndex;
    arcs.push({ from, to, edge: index });
    if (DUAL_OPERATORS.has(link.kind) || NO_DIRECTION_OPERATORS.has(link.kind)) arcs.push({ from: to, to: from, edge: index });
  });
  return arcs;
}
export function infrastructureShortestPath(model, start, end, categories = null) {
  if (!Number.isInteger(start) || !Number.isInteger(end) || start < 0 || end < 0 || start >= model.groups.length || end >= model.groups.length) return null;
  const prev = new Map([[start, null]]);
  const pending = [start];
  const arcs = infrastructureArcs(model, categories);
  for (let cursor = 0; cursor < pending.length && !prev.has(end); cursor++) {
    const current = pending[cursor];
    for (const arc of arcs) {
      if (arc.from !== current || prev.has(arc.to)) continue;
      prev.set(arc.to, { from: current, edge: arc.edge });
      pending.push(arc.to);
    }
  }
  if (!prev.has(end)) return null;
  const nodes = [end], edges = [];
  while (nodes[0] !== start) {
    const prior = prev.get(nodes[0]);
    edges.unshift(prior.edge); nodes.unshift(prior.from);
  }
  return { nodes, edges };
}

export function infrastructureFailureImpact(model, start, categories = ["traffic", "replication", "storage"]) {
  if (!Number.isInteger(start) || start < 0 || start >= model.groups.length) return { nodes: [], edges: [] };
  const arcs = infrastructureArcs(model, categories);
  const visited = new Set([start]), affectedEdges = new Set(), queue = [start];
  for (let cursor = 0; cursor < queue.length; cursor++) {
    for (const arc of arcs) {
      if (arc.to !== queue[cursor]) continue;
      affectedEdges.add(arc.edge);
      if (!visited.has(arc.from)) { visited.add(arc.from); queue.push(arc.from); }
    }
  }
  return { nodes: [...visited], edges: [...affectedEdges] };
}

function shortHostText(group) {
  if (!group.hosts.length) return "";
  if (group.patterns.length === 1) return group.patterns[0].replace(/^\d+\s*[x×]\s*/i, "");
  if (group.hosts.length === 1) return group.hosts[0];
  return `${group.hosts[0]} +${group.hosts.length - 1}`;
}

export function infrastructureNodeDensity(model) {
  if (model.nodes === "compact" || model.nodes === "full") return model.nodes;
  return model.groups.length >= 10 || model.links.length >= 24 ? "compact" : "full";
}

export function infrastructureLayoutDensity(model) {
  if (Object.hasOwn(DENSITY_PROFILES, model.density)) return model.density;
  return model.groups.length >= 10 || model.links.length >= 24 ? "tight" : "normal";
}

function effectiveInfrastructureDensity(model) {
  return model.engine === "dagre" ? infrastructureLayoutDensity(model) : "normal";
}

export function infrastructureMermaid(model, overrideDirection) {
  if (model.errors?.length) throw new Error("Cannot generate a diagram from invalid infrastructure definitions");
  const direction = ["LR", "RL", "TB", "BT"].includes(overrideDirection)
    ? overrideDirection : (model.direction === "AUTO" ? "LR" : model.direction);
  const compact = infrastructureNodeDensity(model) === "compact";
  const engine = model.engine === "dagre" ? "dagre" : "elk";
  const profile = DENSITY_PROFILES[effectiveInfrastructureDensity(model)];
  const settings = {
    layout: engine,
    flowchart: {
      padding: profile.padding,
      diagramPadding: profile.diagramPadding,
      minNodeWidth: profile.minNodeWidth,
      ...(engine === "dagre" ? { nodeSpacing: profile.nodeSpacing, rankSpacing: profile.rankSpacing } : {}),
    },
    themeVariables: { fontSize: `${profile.fontSize}px` },
  };
  const lines = [`%%{init: ${JSON.stringify(settings)}}%%`, `flowchart ${direction}`];
  model.groups.forEach((group, index) => {
    const header = mermaidLabel(group.name);
    if (compact) {
      lines.push(`  rp${index}["${header} · ${group.count}×"]:::${TYPE_CLASSES[group.type] || TYPE_CLASSES.other}`);
    } else {
      const hosts = shortHostText(group);
      const synopsis = hosts ? `<br/>${mermaidLabel(hosts.slice(0, 54))}${hosts.length > 54 ? "…" : ""}` : "";
      lines.push(`  rp${index}["${header}<br/>${group.count} ×${synopsis}"]:::${TYPE_CLASSES[group.type] || TYPE_CLASSES.other}`);
    }
  });
  const edgeStyles = [];
  model.links.forEach((link, index) => {
    const label = mermaidLabel(link.label);
    const reversed = ["<-", "<--"].includes(link.kind);
    const start = reversed ? link.toIndex : link.fromIndex;
    const end = reversed ? link.fromIndex : link.toIndex;
    const arrows = {
      "->": "-->", "-->": "-->", "<-": "-->", "<--": "-->",
      "<->": "<-->", "<-->": "<-->", "--": "---", "---": "---",
      "=>": "==>", "==>": "==>", "<=>": "<-->", "<==>": "<-->",
      "==": "===", "===": "===",
      "~>": "-.->", "-.->": "-.->", "<~>": "<-->", "<-.->": "<-->",
      "~~": "-.-", "-.-": "-.-",
      "..>": "-->", "<..>": "<-->", "..": "---",
      "-x>": "--x", "--x": "--x", "-o>": "--o", "--o": "--o",
    };
    // Mermaid 12.4.1 interprets parentheses and other punctuation inside an
    // unquoted edge label as flowchart syntax (e.g. "cache VIP (1 IP)").
    // mermaidLabel() sanitizes quotes, pipes and markup before quoting.
    lines.push(`  rp${start} rpedge${index}@${arrows[link.kind] || "-->"}${label ? `|"${label}"|` : ""} rp${end}`);
    const settings = { ...link.style };
    if (["<=>", "<==>"].includes(link.kind) && !settings.width) settings.width = 3;
    if (["<~>", "<-.->", "~~", "-.-"].includes(link.kind) && !settings.line) settings.line = "dashed";
    if (["..>", "<..>", ".."].includes(link.kind) && !settings.line) settings.line = "dotted";
    if (BLOCKED_OPERATORS.has(link.kind)) {
      if (!settings.color) settings.color = LINK_COLORS.red;
      if (!settings.width) settings.width = 3;
    }
    const declarations = [];
    if (settings.color) declarations.push(`stroke:${settings.color}`);
    if (settings.width) declarations.push(`stroke-width:${settings.width}px`);
    if (settings.line === "dashed") declarations.push("stroke-dasharray:7 4");
    if (settings.line === "dotted") declarations.push("stroke-dasharray:2 4");
    if (settings.line === "solid") declarations.push("stroke-dasharray:0");
    // Mermaid 12.4.1 can reject a single HEX color followed by a semicolon
    // ("linkStyle 0 stroke:#2563eb;") as UNICODE_TEXT. An explicit, neutral
    // SVG property avoids the lexer bug without changing the line's width.
    if (settings.color && declarations.length === 1) declarations.push("stroke-opacity:1");
    if (declarations.length) edgeStyles.push(`linkStyle ${index} ${declarations.join(",")};`);
  });
  lines.push(...NODE_STYLE, ...edgeStyles);
  lines.push(`classDef infraDensity font-size:${profile.fontSize}px;`);
  lines.push(`class ${model.groups.map((_, index) => `rp${index}`).join(",")} infraDensity;`);
  if (compact) {
    lines.push(`classDef infraCompact font-size:${profile.fontSize}px;`);
    lines.push(`class ${model.groups.map((_, index) => `rp${index}`).join(",")} infraCompact;`);
  }
  return lines.join("\n");
}

function setInfrastructureLayoutOption(diagram, option, value) {
  const values = option === "nodes" ? ["auto", "compact", "full"] : DENSITY_VALUES;
  if (!values.includes(value) || (option === "density" && diagram.dataset.infraEngine !== "dagre")) return false;
  const graph = diagram.querySelector(".infrastructure-diagram__graph");
  const metadata = edgeMetadata(diagram);
  if (!graph || !metadata) return false;
  const current = graph.dataset.mermaidSource || graph.textContent || "";
  const model = {
    ...metadata.topology,
    direction: diagram.dataset.infraDirection,
    engine: diagram.dataset.infraEngine || "elk",
    nodes: option === "nodes" ? value : (diagram.dataset.infraNodes || "auto"),
    density: option === "density" ? value : (diagram.dataset.infraDensity || "auto"),
  };
  const updated = infrastructureMermaid(model, infrastructureMermaidDirection(current));
  diagram.dataset.infraNodes = model.nodes;
  diagram.dataset.infraEffectiveNodes = infrastructureNodeDensity(model);
  diagram.dataset.infraDensity = model.density;
  diagram.dataset.infraEffectiveDensity = effectiveInfrastructureDensity(model);
  const select = diagram.querySelector(option === "nodes" ? "[data-infra-nodes]" : "[data-infra-density]");
  if (select) select.value = value;
  if (updated === current) return false;
  graph.dataset.mermaidSource = updated;
  graph.textContent = updated;
  graph.removeAttribute("data-processed");
  const png = diagram.querySelector("[data-infra-png]");
  if (png) png.disabled = true;
  return true;
}

export function setInfrastructureNodeDensity(diagram, density) {
  return setInfrastructureLayoutOption(diagram, "nodes", density);
}

export function setInfrastructureLayoutDensity(diagram, density) {
  return setInfrastructureLayoutOption(diagram, "density", density);
}

export function updateInfrastructureResponsiveLayout(root) {
  let changed = false;
  for (const diagram of root.querySelectorAll('.infrastructure-diagram')) {
    const controller = infrastructureControllers.get(diagram);
    if (controller) updateInfrastructureZoom(diagram, controller);
  }
  for (const diagram of root.querySelectorAll('.infrastructure-diagram[data-infra-direction="AUTO"]')) {
    const graph = diagram.querySelector('.infrastructure-diagram__graph');
    if (!graph) continue;
    const width = diagram.getBoundingClientRect().width;
    if (width <= 0) continue;
    const count = Number(diagram.dataset.infraGroups) || 0;
    const desired = width < 720 || (count > 12 && width < 1080) ? "TB" : "LR";
    const source = graph.dataset.mermaidSource || graph.textContent || "";
    if (!infrastructureMermaidDirection(source)) continue;
    if (infrastructureMermaidDirection(source) === desired) continue;
    const updated = replaceInfrastructureMermaidDirection(source, desired);
    graph.dataset.mermaidSource = updated;
    graph.textContent = updated;
    graph.removeAttribute("data-processed");
    changed = true;
  }
  return changed;
}

const infrastructureControllers = new WeakMap();
const EDGE_ID_PATTERN = /(?:^|[^a-zA-Z0-9])rpedge(\d+)(?!\d)/;
const NODE_ID_PATTERN = /(?:^|[^a-zA-Z0-9])rp(\d+)(?!\d)/;

function svgAttributeValues(element) {
  const values = [element.id?.baseVal || element.id || "", element.getAttribute("data-id") || "", element.getAttribute("class") || ""];
  const nested = element.querySelectorAll?.("[id], [data-id]") || [];
  for (const child of nested) values.push(child.id?.baseVal || child.id || "", child.getAttribute("data-id") || "");
  return values.map(value => String(value));
}

function edgeMetadata(diagram) {
  try {
    const edges = JSON.parse(diagram.dataset.infraEdges || "[]");
    const names = JSON.parse(diagram.dataset.infraNames || "[]");
    const topology = JSON.parse(diagram.dataset.infraTopology || "null");
    if (!Array.isArray(edges) || !Array.isArray(names) || names.length > MAX_GROUPS || edges.length > MAX_CONNECTIONS) return null;
    if (!edges.every(pair => Array.isArray(pair) && pair.length === 2 && pair.every(id => Number.isInteger(id) && id >= 0 && id < names.length))) return null;
    if (!names.every(name => typeof name === "string" && name.length <= 80)) return null;
    if (!topology || !Array.isArray(topology.groups) || !Array.isArray(topology.links)
      || topology.groups.length !== names.length || topology.links.length !== edges.length
      || topology.groups.some(g => !Array.isArray(g.hosts) || g.hosts.length > MAX_HOSTS_PER_GROUP)) return null;
    return { edges, names, topology };
  } catch { return null; }
}

function mermaidNodeIndex(node, namesCount) {
  const matches = svgAttributeValues(node);
  for (const value of matches) {
    const match = value.match(NODE_ID_PATTERN);
    if (match && Number(match[1]) < namesCount) return Number(match[1]);
  }
  return -1;
}

function edgeEndpoints(edge) {
  const values = svgAttributeValues(edge);
  const classes = values.join(" ");
  const source = classes.match(/\bLS-rp(\d+)\b/);
  const target = classes.match(/\bLE-rp(\d+)\b/);
  if (source && target) return [Number(source[1]), Number(target[1])];
  const id = values.map(value => value.match(/(?:^|[\s-])L[-_]rp(\d+)[-_]rp(\d+)(?:[-_]|$)/)).find(Boolean);
  return id ? [Number(id[1]), Number(id[2])] : null;
}

function bindSvgEdges(svg, edges) {
  const paths = [...svg.querySelectorAll("g.edgePath")];
  const rendered = paths.length ? paths : [...svg.querySelectorAll("path.flowchart-link")];
  const used = new Set();
  const indexed = new Map();
  const pending = [];
  for (const edge of rendered) {
    let found = -1;
    for (const value of svgAttributeValues(edge)) {
      const match = value.match(EDGE_ID_PATTERN);
      if (match && Number(match[1]) < edges.length) { found = Number(match[1]); break; }
    }
    if (found >= 0 && !used.has(found)) { indexed.set(found, edge); used.add(found); }
    else pending.push(edge);
  }
  for (const edge of [...pending]) {
    const pair = edgeEndpoints(edge);
    if (!pair) continue;
    const index = edges.findIndex((value, i) => !used.has(i) && value[0] === pair[0] && value[1] === pair[1]);
    if (index >= 0) { indexed.set(index, edge); used.add(index); pending.splice(pending.indexOf(edge), 1); }
  }
  if (rendered.length === edges.length && pending.length === edges.length - used.size) {
    const remaining = edges.map((_, i) => i).filter(i => !used.has(i));
    pending.forEach((edge, i) => indexed.set(remaining[i], edge));
  }
  for (const [index, edge] of indexed) edge.setAttribute("data-infra-edge", String(index));
  return indexed;
}
export function infrastructureNodeRelations(model, selectedIndex) {
  const edges = model?.links || [];
  const neighbors = new Set();
  const related = [];
  edges.forEach((link, index) => {
    if (link.fromIndex !== selectedIndex && link.toIndex !== selectedIndex) return;
    related.push(index);
    neighbors.add(link.fromIndex === selectedIndex ? link.toIndex : link.fromIndex);
  });
  neighbors.delete(selectedIndex);
  return { edges: related, neighbors: [...neighbors] };
}

function currentInfrastructureCategories(diagram) {
  const filter = diagram.querySelector("[data-infra-filter]")?.value || "all";
  return filter === "all" ? null : [filter];
}

function renderInfrastructureDetails(diagram, controller, selected) {
  const panel = diagram.querySelector("[data-infra-details]");
  if (!panel) return;
  if (selected === null) { panel.hidden = true; panel.replaceChildren(); return; }
  const group = controller.topology.groups[selected];
  if (!group) return;
  panel.hidden = false;
  panel.replaceChildren();
  const heading = document.createElement("strong");
  heading.textContent = `${group.name} · ${group.count} host(s) · ${group.type}`;
  panel.append(heading);
  const hosts = document.createElement("div");
  hosts.className = "infrastructure-diagram__host-list";
  if (group.hosts.length) {
    for (const name of group.hosts) {
      const code = document.createElement("code"); code.textContent = name;
      hosts.append(code);
    }
  } else hosts.textContent = diagram.dataset.infraUnnamed || "Hostnames not specified";
  panel.append(hosts);
  const relationships = document.createElement("ul");
  controller.topology.links.forEach(link => {
    if (link.fromIndex !== selected && link.toIndex !== selected) return;
    const other = link.fromIndex === selected ? link.toIndex : link.fromIndex;
    const item = document.createElement("li");
    const category = infrastructureLinkCategory(link, controller.topology.groups);
    item.textContent = `${BLOCKED_OPERATORS.has(link.kind) ? "×" : link.fromIndex === selected ? "→" : "←"} ${controller.names[other]} · ${category}${link.label ? ` · ${link.label}` : ""}`;
    relationships.append(item);
  });
  panel.append(relationships);
}

function resetInfrastructureMode(diagram) {
  delete diagram.dataset.infraSelected;
  delete diagram.dataset.infraRouteStart;
  delete diagram.dataset.infraRouteEnd;
  delete diagram.dataset.infraFailure;
}

function renderInfrastructureFocus(diagram, controller) {
  const { names, edges, nodes, svgEdges, topology } = controller;
  const filter = currentInfrastructureCategories(diagram);
  const visible = new Set(topology.links.map((link, i) => !filter || filter.includes(infrastructureLinkCategory(link, topology.groups)) ? i : -1).filter(i => i >= 0));
  const mode = diagram.querySelector("[data-infra-mode]")?.value || "focus";
  const selected = Number(diagram.dataset.infraSelected);
  const selectedValid = diagram.dataset.infraSelected !== undefined && Number.isInteger(selected) && selected >= 0 && selected < names.length;
  const routeStart = Number(diagram.dataset.infraRouteStart);
  const routeEnd = Number(diagram.dataset.infraRouteEnd);
  const hasStart = diagram.dataset.infraRouteStart !== undefined;
  const hasEnd = diagram.dataset.infraRouteEnd !== undefined;
  const failed = Number(diagram.dataset.infraFailure);
  const hasFailure = diagram.dataset.infraFailure !== undefined;
  const path = mode === "path" && hasStart && hasEnd ? infrastructureShortestPath(topology, routeStart, routeEnd, filter) : null;
  const impact = mode === "failure" && hasFailure ? infrastructureFailureImpact(topology, failed,
    filter || ["traffic", "replication", "storage"]) : null;
  const highlightedEdges = new Set();
  const highlightedNodes = new Set();
  if (mode === "focus" && selectedValid) {
    highlightedNodes.add(selected);
    edges.forEach((pair, index) => {
      if (!visible.has(index) || (pair[0] !== selected && pair[1] !== selected)) return;
      highlightedEdges.add(index); highlightedNodes.add(pair[0]); highlightedNodes.add(pair[1]);
    });
  }
  if (mode === "path" && hasStart) {
    highlightedNodes.add(routeStart);
    if (path) { path.nodes.forEach(index => highlightedNodes.add(index)); path.edges.forEach(index => highlightedEdges.add(index)); }
    else if (hasEnd) highlightedNodes.add(routeEnd);
  }
  if (mode === "failure" && hasFailure) {
    impact.nodes.forEach(index => highlightedNodes.add(index));
    impact.edges.forEach(index => highlightedEdges.add(index));
  }
  const active = highlightedNodes.size > 0;
  diagram.classList.toggle("infrastructure-diagram--focused", active);
  diagram.classList.toggle("infrastructure-diagram--flowing", active && diagram.dataset.infraAnimated === "true");
  for (const [index, node] of nodes) {
    const primary = (mode === "focus" && selectedValid && selected === index) ||
      (mode === "path" && hasStart && routeStart === index) || (mode === "failure" && hasFailure && failed === index);
    node.classList.toggle("infra-node--selected", primary);
    node.classList.toggle("infra-node--neighbor", active && highlightedNodes.has(index) && !primary);
    node.classList.toggle("infra-node--dim", active && !highlightedNodes.has(index));
    node.setAttribute("aria-pressed", String(primary));
  }
  for (const [index, edge] of svgEdges) {
    edge.classList.toggle("infra-edge--active", active && highlightedEdges.has(index));
    edge.classList.toggle("infra-edge--dim", !visible.has(index) || (active && !highlightedEdges.has(index)));
    edge.classList.toggle("infra-edge--filtered", !visible.has(index));
  }
  diagram.querySelectorAll(".infrastructure-diagram__group").forEach((group, index) => {
    group.classList.toggle("infra-group--selected", active && (mode === "focus" ? selectedValid && selected === index : highlightedNodes.has(index)));
  });
  const clear = diagram.querySelector("[data-infra-clear]");
  if (clear) clear.hidden = !active;
  const animate = diagram.querySelector("[data-infra-animation]");
  if (animate) animate.setAttribute("aria-pressed", String(diagram.dataset.infraAnimated === "true"));
  const status = diagram.querySelector("[data-infra-status]");
  if (status) {
    if (mode === "path") {
      status.textContent = !hasStart ? (diagram.dataset.infraPathStart || "Select the starting node")
        : !hasEnd ? (diagram.dataset.infraPathEnd || "Select the destination node")
          : path ? `${path.nodes.map(i => names[i]).join(" → ")} (${path.edges.length})`
            : (diagram.dataset.infraPathMissing || "No directed path for the selected filter");
    } else if (mode === "failure") {
      status.textContent = !hasFailure ? (diagram.dataset.infraFailureHint || "Select a failed node")
        : `${names[failed]} · ${impact.nodes.length - 1} ${diagram.dataset.infraPotential || "potentially affected groups"}`;
    } else if (selectedValid) {
      const template = diagram.dataset.infraSelectedMessage || "{name}: {count} connections";
      status.textContent = template.replace("{name}", names[selected]).replace("{count}", String(highlightedEdges.size));
    } else status.textContent = diagram.dataset.infraHint || "Select a block to highlight connections";
  }
  renderInfrastructureDetails(diagram, controller, mode === "focus" && selectedValid ? selected : mode === "path" && hasEnd ? routeEnd : mode === "path" && hasStart ? routeStart : mode === "failure" && hasFailure ? failed : null);
}

function setInfrastructureSelection(diagram, index) {
  const controller = infrastructureControllers.get(diagram);
  if (!controller || index < 0 || index >= controller.names.length) return;
  const mode = diagram.querySelector("[data-infra-mode]")?.value || "focus";
  if (mode === "path") {
    if (diagram.dataset.infraRouteStart === undefined || diagram.dataset.infraRouteEnd !== undefined) {
      resetInfrastructureMode(diagram);
      diagram.dataset.infraRouteStart = String(index);
    } else diagram.dataset.infraRouteEnd = String(index);
  } else if (mode === "failure") {
    if (diagram.dataset.infraFailure === String(index)) delete diagram.dataset.infraFailure;
    else diagram.dataset.infraFailure = String(index);
  } else {
    if (diagram.dataset.infraSelected === String(index)) delete diagram.dataset.infraSelected;
    else diagram.dataset.infraSelected = String(index);
  }
  renderInfrastructureFocus(diagram, controller);
}

export function updateInfrastructureZoomDirective(markdown, sourceLine, percentage) {
  const value = Number(percentage);
  if (!Number.isInteger(value) || value < 40 || value > 250 || value % 5 !== 0) return null;
  const lines = String(markdown).split("\n");
  const start = Number(sourceLine) - 1;
  if (!Number.isInteger(start) || start < 0 || start >= lines.length) return null;
  const opener = lines[start].match(/^([ \t]*)(`{3,}|~{3,})[ \t]*infra[ \t]*$/i);
  if (!opener) return null;
  const fence = opener[2];
  let finish = -1;
  for (let index = start + 1; index < lines.length; index++) {
    const closing = lines[index].match(/^[ \t]*(`{3,}|~{3,})[ \t]*$/);
    if (closing && closing[1][0] === fence[0] && closing[1].length >= fence.length) {
      finish = index;
      break;
    }
  }
  if (finish < 0) return null;
  let foundZoom = false;
  let changed = false;
  for (let index = start + 1; index < finish; index++) {
    const existing = lines[index].match(/^([ \t]*)zoom[ \t]*:[ \t]*(.*)$/i);
    if (!existing) continue;
    foundZoom = true;
    const updated = `${existing[1]}zoom: ${value}`;
    if (lines[index] !== updated) { lines[index] = updated; changed = true; }
  }
  if (foundZoom) return changed ? lines.join("\n") : markdown;
  let insertAt = start + 1;
  for (let index = start + 1; index < finish; index++) {
    const entry = lines[index].trim();
    if (!entry || /^(#|\/\/|;)/.test(entry)) continue;
    if (!/^(?:title|tytul|tytu\u0142|direction|kierunek|layout|uklad|uk\u0142ad|view|widok|node-size|engine|layout-engine|density|print-hosts|expand-hosts-in-print|advanced_servers|advanced_connections|advenced_servers|advenced_connections)\s*:/i.test(entry)) break;
    insertAt = index + 1;
  }
  lines.splice(insertAt, 0, `${opener[1]}zoom: ${value}`);
  return lines.join("\n");
}

export function infrastructureZoomWidth(natural, available, view, percentage) {
  const base = view === "scroll" ? natural : Math.min(natural, available);
  return Math.max(1, Math.round(Math.max(1, base) * percentage / 100));
}

export function infrastructureOverviewWidth(naturalWidth, naturalHeight, availableWidth, availableHeight) {
  if (![naturalWidth, naturalHeight, availableWidth, availableHeight].every(value => Number.isFinite(value) && value > 0)) return 0;
  return Math.max(1, Math.min(naturalWidth, availableWidth, availableHeight * naturalWidth / naturalHeight));
}

export function infrastructureWheelZoomRatio(currentWidth, baseWidth, deltaPixels) {
  if (![currentWidth, baseWidth, deltaPixels].every(Number.isFinite) || currentWidth <= 0 || baseWidth <= 0) return 0;
  return Math.min(4, Math.max(.01, currentWidth / baseWidth * Math.exp(-Math.max(-400, Math.min(400, deltaPixels)) * .0012)));
}

const INFRA_PNG_PADDING = 16;
const INFRA_PNG_MAX_SIDE = 8192;
const INFRA_PNG_MAX_PIXELS = 32_000_000;

export function infrastructurePngFilename(title) {
  const safe = String(title || "").normalize("NFKC")
    .replace(/[\x00-\x1f\x7f/\\:*?"<>|]+/g, "-")
    .replace(/\s+/g, " ").replace(/^[.\s-]+|[.\s-]+$/g, "")
    .slice(0, 90).replace(/[.\s-]+$/g, "");
  return `infra-${safe || "diagram"}.png`;
}

export function infrastructurePngDimensions(width, height) {
  if (![width, height].every(value => Number.isFinite(value) && value > 0)) return null;
  const paddedWidth = width + INFRA_PNG_PADDING * 2;
  const paddedHeight = height + INFRA_PNG_PADDING * 2;
  const scale = Math.min(2, INFRA_PNG_MAX_SIDE / paddedWidth, INFRA_PNG_MAX_SIDE / paddedHeight,
    Math.sqrt(INFRA_PNG_MAX_PIXELS / (paddedWidth * paddedHeight)));
  return {
    width: Math.max(1, Math.floor(paddedWidth * scale)),
    height: Math.max(1, Math.floor(paddedHeight * scale)), scale
  };
}

function infrastructureSvgViewBox(svg) {
  const box = svg.getAttribute("viewBox")?.trim().split(/[ ,]+/).map(Number);
  if (!box || box.length !== 4 || !box.every(Number.isFinite) || box[2] <= 0 || box[3] <= 0) return null;
  return { width: box[2], height: box[3] };
}

function prepareInfrastructureSvgForPng(svg) {
  const copy = svg.cloneNode(true);
  const svgNs = "http://www.w3.org/2000/svg";
  const foreignObjects = [...svg.querySelectorAll("foreignObject")];
  const copies = [...copy.querySelectorAll("foreignObject")];
  foreignObjects.forEach((source, index) => {
    const target = copies[index];
    if (!target) return;
    const label = source.querySelector(".nodeLabel, .edgeLabel, span, p") || source.firstElementChild || source;
    const style = source.ownerDocument.defaultView.getComputedStyle(label);
    const bounds = source.getBBox();
    const centerX = bounds.x + bounds.width / 2;
    const centerY = bounds.y + bounds.height / 2;
    const fontSize = Number.parseFloat(style.fontSize) || 14;
    const lineHeight = Number.parseFloat(style.lineHeight) || fontSize * 1.2;
    const lines = String(source.firstElementChild?.innerText || label.innerText || source.textContent || "").replace(/\u00a0/g, " ")
      .split(/\r?\n/).map(line => line.trim());
    while (lines.length > 1 && !lines[lines.length - 1]) lines.pop();
    const text = source.ownerDocument.createElementNS(svgNs, "text");
    text.setAttribute("text-anchor", "middle");
    text.setAttribute("dominant-baseline", "middle");
    text.setAttribute("fill", style.color || "#333333");
    text.setAttribute("font-family", style.fontFamily || "Arial, sans-serif");
    text.setAttribute("font-size", String(fontSize));
    text.setAttribute("font-weight", style.fontWeight || "400");
    if (style.fontStyle !== "normal") text.setAttribute("font-style", style.fontStyle);
    text.setAttribute("x", String(centerX));
    text.setAttribute("y", String(centerY - (lines.length - 1) * lineHeight / 2));
    lines.forEach((line, lineIndex) => {
      const span = source.ownerDocument.createElementNS(svgNs, "tspan");
      span.setAttribute("x", String(centerX));
      if (lineIndex) span.setAttribute("dy", String(lineHeight));
      span.textContent = line || " ";
      text.append(span);
    });
    target.replaceWith(text);
  });
  copy.querySelectorAll("script, animate, animateMotion, animateTransform").forEach(element => element.remove());
  copy.querySelectorAll(".infra-node--selected, .infra-node--neighbor, .infra-node--dim, .infra-edge--active, .infra-edge--dim, .infra-edge--filtered")
    .forEach(element => element.classList.remove("infra-node--selected", "infra-node--neighbor", "infra-node--dim",
      "infra-edge--active", "infra-edge--dim", "infra-edge--filtered"));
  copy.removeAttribute("style"); // Drop preview zoom and its CSS custom properties.
  copy.setAttribute("xmlns", svgNs);
  const box = infrastructureSvgViewBox(svg);
  if (box) {
    copy.setAttribute("width", String(box.width));
    copy.setAttribute("height", String(box.height));
  }
  return copy;
}

async function infrastructureSvgImage(svgMarkup) {
  const url = URL.createObjectURL(new Blob([svgMarkup], { type: "image/svg+xml;charset=utf-8" }));
  try {
    const image = new Image();
    await new Promise((resolve, reject) => {
      image.onload = resolve;
      image.onerror = () => reject(new Error("Could not render infrastructure SVG"));
      image.src = url;
    });
    return image;
  } finally { URL.revokeObjectURL(url); }
}

export async function exportInfrastructurePng(diagram) {
  const graph = diagram.querySelector(".infrastructure-diagram__graph");
  const svg = graph?.querySelector("svg");
  const viewBox = svg && infrastructureSvgViewBox(svg);
  if (!viewBox) throw new Error("Infrastructure SVG is not ready");
  const dimensions = infrastructurePngDimensions(viewBox.width, viewBox.height);
  if (!dimensions) throw new Error("Invalid infrastructure SVG dimensions");
  const clone = prepareInfrastructureSvgForPng(svg);
  const markup = new XMLSerializer().serializeToString(clone);
  const image = await infrastructureSvgImage(markup);
  const canvas = diagram.ownerDocument.createElement("canvas");
  canvas.width = dimensions.width;
  canvas.height = dimensions.height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("Canvas is unavailable");
  const background = graph.ownerDocument.defaultView.getComputedStyle(graph).backgroundColor;
  context.fillStyle = background && background !== "transparent" && !/^rgba\([^)]*,\s*0\s*\)$/.test(background)
    ? background : "#ffffff";
  context.fillRect(0, 0, canvas.width, canvas.height);
  const offset = INFRA_PNG_PADDING * dimensions.scale;
  context.drawImage(image, offset, offset, viewBox.width * dimensions.scale, viewBox.height * dimensions.scale);
  const blob = await new Promise((resolve, reject) => {
    try { canvas.toBlob(resolve, "image/png"); } catch (error) { reject(error); }
  });
  if (!blob) throw new Error("Could not encode infrastructure PNG");
  const file = infrastructurePngFilename(diagram.querySelector(".infrastructure-diagram__title")?.textContent);
  const url = URL.createObjectURL(blob);
  try {
    const anchor = diagram.ownerDocument.createElement("a");
    anchor.href = url;
    anchor.download = file;
    anchor.hidden = true;
    diagram.ownerDocument.body.append(anchor);
    anchor.click();
    anchor.remove();
  } finally {
    setTimeout(() => URL.revokeObjectURL(url), 60_000);
  }
  return file;
}

function updateInfrastructureZoom(diagram, controller, anchor = null) {
  const graph = diagram.querySelector(".infrastructure-diagram__graph");
  const svg = controller?.svg;
  if (!graph || !svg) return;
  const requested = Number(diagram.dataset.infraZoom);
  const percentage = Number.isFinite(requested) && requested > 0
    ? Math.min(250, Math.max(40, requested)) : 100;
  diagram.dataset.infraZoom = String(percentage);
  const overview = diagram.dataset.infraFit === "true";
  const fitButton = diagram.querySelector("[data-infra-fit]");
  if (fitButton) fitButton.setAttribute("aria-pressed", String(overview));
  const label = diagram.querySelector("[data-infra-zoom-label]");
  if (label) label.textContent = `${percentage}%`;
  const slider = diagram.querySelector("[data-infra-zoom-range]");

  const box = svg.getAttribute("viewBox")?.trim().split(/[ ,]+/).map(Number);
  const natural = box?.length === 4 && Number.isFinite(box[2]) && box[2] > 0 ? box[2] : 0;
  const naturalHeight = box?.length === 4 && Number.isFinite(box[3]) && box[3] > 0 ? box[3] : 0;
  if (!natural || !naturalHeight) return;
  if (graph.clientWidth <= 0) return;
  const styles = getComputedStyle(graph);
  const available = Math.max(1, graph.clientWidth - parseFloat(styles.paddingLeft || 0) - parseFloat(styles.paddingRight || 0) - 4);
  const maxHeight = Number.parseFloat(styles.maxHeight);
  const fallbackHeight = (graph.ownerDocument?.defaultView?.innerHeight || 800) * .65;
  const viewer = diagram.classList.contains("infrastructure-diagram--expanded") ||
    diagram.classList.contains("infrastructure-diagram--standalone");
  const height = viewer ? graph.clientHeight : (Number.isFinite(maxHeight) && maxHeight > 0 ? maxHeight : fallbackHeight);
  const availableHeight = Math.max(1, height
    - parseFloat(styles.paddingTop || 0) - parseFloat(styles.paddingBottom || 0) - 4);
  const view = diagram.classList.contains("infrastructure-diagram--scroll") ? "scroll" : "fit";
  const baseWidth = infrastructureZoomWidth(natural, available, view, 100);
  const wheelRatio = Number(diagram.dataset.infraWheelRatio);
  const wheelActive = !overview && Number.isFinite(wheelRatio) && wheelRatio >= .01 && wheelRatio <= 4;
  const width = overview
    ? infrastructureOverviewWidth(natural, naturalHeight, available, availableHeight)
    : wheelActive ? baseWidth * wheelRatio : infrastructureZoomWidth(natural, available, view, percentage);
  if (overview && label) {
    const scale = width / natural * 100;
    label.textContent = `${scale < 10 ? scale.toFixed(1) : Math.round(scale)}%`;
    label.title = fitButton?.title || "Fit entire diagram";
  } else if (wheelActive && label) {
    const scale = width / baseWidth * 100;
    label.textContent = `${scale < 10 ? scale.toFixed(1) : Math.round(scale)}%`;
    label.removeAttribute("title");
  } else if (label) label.removeAttribute("title");
  if (slider) slider.value = String(wheelActive
    ? Math.round(Math.max(40, Math.min(250, wheelRatio * 100)) / 5) * 5 : percentage);

  const before = anchor ? svg.getBoundingClientRect() : null;
  const pointerX = before?.width > 0 ? Math.max(0, Math.min(1, (anchor.clientX - before.left) / before.width)) : 0;
  const pointerY = before?.height > 0 ? Math.max(0, Math.min(1, (anchor.clientY - before.top) / before.height)) : 0;
  const previous = svg.getBoundingClientRect().width;
  if (Math.abs(previous - width) > .5) {
    const horizontalCenter = !anchor ? (graph.scrollLeft + graph.clientWidth / 2) / Math.max(1, graph.scrollWidth) : 0;
    const verticalCenter = !anchor ? (graph.scrollTop + graph.clientHeight / 2) / Math.max(1, graph.scrollHeight) : 0;
    svg.style.setProperty("--infra-zoom-width", `${width}px`);
    if (anchor) {
      const after = svg.getBoundingClientRect();
      graph.scrollLeft += after.left + pointerX * after.width - anchor.clientX;
      graph.scrollTop += after.top + pointerY * after.height - anchor.clientY;
    } else {
      graph.scrollLeft = horizontalCenter * graph.scrollWidth - graph.clientWidth / 2;
      graph.scrollTop = verticalCenter * graph.scrollHeight - graph.clientHeight / 2;
    }
  } else svg.style.setProperty("--infra-zoom-width", `${width}px`);
  updateInfrastructureMinimap(diagram, controller);
}

export function refreshInfrastructureViewport(diagram) {
  const controller = infrastructureControllers.get(diagram);
  if (controller) updateInfrastructureZoom(diagram, controller);
}

function updateInfrastructureMinimap(diagram, controller) {
  const svg = controller?.svg;
  const graph = diagram.querySelector(".infrastructure-diagram__graph");
  const panel = diagram.querySelector("[data-infra-minimap]");
  if (!svg || !graph || !panel) return;
  const miniature = panel.querySelector("svg");
  if (!miniature || panel.dataset.infraSvg !== (svg.id || "topology")) {
    panel.replaceChildren();
    panel.dataset.infraSvg = svg.id || "topology";
    const copy = svg.cloneNode(true);
    copy.removeAttribute("id");
    copy.removeAttribute("style");
    copy.querySelectorAll("script, foreignObject").forEach(node => node.remove());
    copy.removeAttribute("aria-label");
    copy.removeAttribute("role");
    copy.querySelectorAll("[id]").forEach(node => node.removeAttribute("id"));
    copy.querySelectorAll("[data-infra-node], [data-infra-edge]").forEach(node => {
      node.removeAttribute("data-infra-node"); node.removeAttribute("data-infra-edge");
      node.removeAttribute("role"); node.removeAttribute("tabindex"); node.removeAttribute("aria-pressed");
    });

    copy.querySelectorAll(".infra-edge--active, .infra-edge--dim, .infra-edge--filtered, .infra-node--selected, .infra-node--neighbor, .infra-node--dim").forEach(node => {
      node.classList.remove("infra-edge--active", "infra-edge--dim", "infra-edge--filtered", "infra-node--selected", "infra-node--neighbor", "infra-node--dim");
    });
    copy.setAttribute("aria-hidden", "true");
    panel.append(copy);
    const viewport = document.createElement("div");
    viewport.className = "infrastructure-diagram__minimap-viewport";
    panel.append(viewport);
  }
  const viewport = panel.querySelector(".infrastructure-diagram__minimap-viewport");
  if (!viewport) return;
  viewport.style.width = `${Math.min(100, graph.clientWidth / Math.max(1, graph.scrollWidth) * 100)}%`;
  viewport.style.left = `${graph.scrollLeft / Math.max(1, graph.scrollWidth) * 100}%`;
  viewport.style.height = `${Math.min(100, graph.clientHeight / Math.max(1, graph.scrollHeight) * 100)}%`;
  viewport.style.top = `${graph.scrollTop / Math.max(1, graph.scrollHeight) * 100}%`;
}

function attachInfrastructurePan(diagram, graph) {
  let gesture = null;
  let suppressClick = false;
  const win = graph.ownerDocument.defaultView;

  const endGesture = () => {
    if (!gesture) return;
    if (gesture.dragging) {
      graph.classList.remove("infrastructure-diagram__graph--panning");
      suppressClick = true;
    }
    gesture = null;
    win.removeEventListener("pointermove", onMove);
    win.removeEventListener("pointerup", onEnd);
    win.removeEventListener("pointercancel", onCancel);
    win.removeEventListener("blur", onCancel);
  };
  const onMove = event => {
    if (!gesture || event.pointerId !== gesture.pointerId) return;
    const dx = event.clientX - gesture.x;
    const dy = event.clientY - gesture.y;
    if (!gesture.dragging) {
      if (Math.hypot(dx, dy) < 5) return;
      gesture.dragging = true;
      graph.classList.add("infrastructure-diagram__graph--panning");
    }
    event.preventDefault();
    graph.scrollLeft = gesture.left - dx;
    graph.scrollTop = gesture.top - dy;
  };
  const onEnd = event => {
    if (gesture && event.pointerId === gesture.pointerId) endGesture();
  };
  const onCancel = () => endGesture();

  graph.addEventListener("pointerdown", event => {
    if (event.button !== 0 || !event.isPrimary || gesture ||
      event.target?.closest?.("a, button, input, select, textarea, [contenteditable='true']")) return;
    suppressClick = false;
    gesture = {
      pointerId: event.pointerId,
      x: event.clientX, y: event.clientY,
      left: graph.scrollLeft, top: graph.scrollTop,
      dragging: false,
    };
    win.addEventListener("pointermove", onMove, { passive: false });
    win.addEventListener("pointerup", onEnd);
    win.addEventListener("pointercancel", onCancel);
    win.addEventListener("blur", onCancel);
  });

  graph.addEventListener("click", event => {
    if (!suppressClick) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    suppressClick = false;
  }, true);
  graph.addEventListener("dragstart", event => {
    if (gesture) event.preventDefault();
  });
}

let infrastructureFullscreenSession = null;

function openInfrastructureFullscreen(diagram) {
  if (infrastructureFullscreenSession?.diagram === diagram) return;
  infrastructureFullscreenSession?.close();
  const doc = diagram.ownerDocument;
  const win = doc.defaultView;
  const button = diagram.querySelector("[data-infra-fullscreen]");
  const graph = diagram.querySelector(".infrastructure-diagram__graph");
  if (!graph) return;
  const previousFit = diagram.dataset.infraFit;
  const previousWheelRatio = diagram.dataset.infraWheelRatio;
  const oldRole = diagram.getAttribute("role");
  const oldModal = diagram.getAttribute("aria-modal");
  const oldLabel = diagram.getAttribute("aria-label");
  const observer = new MutationObserver(() => {
    if (!diagram.isConnected) session.close();
  });
  let closed = false;
  const refresh = () => win.requestAnimationFrame(() => {
    if (!closed && diagram.isConnected) refreshInfrastructureViewport(diagram);
  });
  const restore = () => {
    if (closed) return;
    closed = true;
    observer.disconnect();
    doc.removeEventListener("fullscreenchange", onFullscreenChange);
    doc.removeEventListener("keydown", onKeydown, true);
    win.removeEventListener("resize", refresh);
    doc.documentElement.classList.remove("infrastructure-viewer-active");
    diagram.classList.remove("infrastructure-diagram--expanded");
    if (oldRole === null) diagram.removeAttribute("role"); else diagram.setAttribute("role", oldRole);
    if (oldModal === null) diagram.removeAttribute("aria-modal"); else diagram.setAttribute("aria-modal", oldModal);
    if (oldLabel === null) diagram.removeAttribute("aria-label"); else diagram.setAttribute("aria-label", oldLabel);
    if (previousFit === undefined) delete diagram.dataset.infraFit; else diagram.dataset.infraFit = previousFit;
    if (previousWheelRatio === undefined) delete diagram.dataset.infraWheelRatio;
    else diagram.dataset.infraWheelRatio = previousWheelRatio;
    button?.setAttribute("aria-pressed", "false");
    if (button) {
      button.textContent = button.dataset.infraOpenLabel || "Fullscreen";
      button.setAttribute("aria-label", button.textContent);
      button.title = button.textContent;
    }
    if (infrastructureFullscreenSession === session) infrastructureFullscreenSession = null;
    refreshInfrastructureViewport(diagram);
    if (diagram.isConnected) button?.focus({ preventScroll: true });
  };
  const close = () => {
    if (closed) return;
    if (doc.fullscreenElement === diagram) {
      void doc.exitFullscreen().catch(restore);
    } else restore();
  };
  const onFullscreenChange = () => {
    if (closed) return;
    if (doc.fullscreenElement === diagram) refresh();
    else restore(); // Escape may exit native fullscreen before its entry event fires.
  };
  const onKeydown = event => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopImmediatePropagation();
      close();
    }
  };
  const session = { diagram, close };
  infrastructureFullscreenSession = session;
  diagram.classList.add("infrastructure-diagram--expanded");
  doc.documentElement.classList.add("infrastructure-viewer-active");
  diagram.setAttribute("role", "dialog");
  diagram.setAttribute("aria-modal", "true");
  diagram.setAttribute("aria-label", diagram.querySelector(".infrastructure-diagram__title")?.textContent || "Infrastructure diagram");
  button?.setAttribute("aria-pressed", "true");
  if (button) {
    button.textContent = button.dataset.infraCloseLabel || "Exit fullscreen";
    button.setAttribute("aria-label", button.textContent);
    button.title = button.textContent;
  }
  delete diagram.dataset.infraWheelRatio;
  diagram.dataset.infraFit = "true";
  doc.addEventListener("keydown", onKeydown, true);
  doc.addEventListener("fullscreenchange", onFullscreenChange);
  win.addEventListener("resize", refresh);
  observer.observe(doc.body, { childList: true, subtree: true });
  refresh();
  button?.focus({ preventScroll: true });
  if (typeof diagram.requestFullscreen === "function") {
    try { void diagram.requestFullscreen().catch(() => { /* CSS fullscreen remains available. */ }); }
    catch { /* CSS fallback remains active. */ }
  }
}

function openInfrastructureWindow(diagram) {
  const win = diagram.ownerDocument.defaultView;
  const popup = win.open("about:blank", "_blank", "width=1400,height=900,resizable=yes,scrollbars=yes");
  if (!popup) return false;
  try {
    const source = diagram.ownerDocument;
    const doc = popup.document;
    const title = diagram.querySelector(".infrastructure-diagram__title")?.textContent || "Infrastructure diagram";
    doc.title = title;
    doc.documentElement.lang = source.documentElement.lang;
    doc.documentElement.dataset.theme = source.documentElement.dataset.theme || "dark";
    doc.documentElement.style.colorScheme = source.documentElement.style.colorScheme || doc.documentElement.dataset.theme;
    doc.body.className = "infrastructure-viewer-page";
    const viewport = doc.createElement("meta");
    viewport.name = "viewport";
    viewport.content = "width=device-width, initial-scale=1";
    doc.head.append(viewport);
    for (const sheet of source.querySelectorAll('link[data-rustpad-shell-css]')) {
      doc.head.append(sheet.cloneNode(true));
    }
    const importMap = source.querySelector('script[type="importmap"]');
    if (importMap) {
      const map = doc.createElement("script");
      map.type = "importmap";
      map.nonce = importMap.nonce;
      map.textContent = importMap.textContent;
      doc.head.append(map);
    }
    const clone = doc.importNode(diagram, true);
    clone.classList.remove("infrastructure-diagram--expanded");
    clone.classList.add("infrastructure-diagram--standalone");
    clone.removeAttribute("role");
    clone.removeAttribute("aria-modal");
    doc.body.append(clone);
    const script = doc.createElement("script");
    script.type = "module";
    const moduleUrl = new URL("infrastructure-viewer.js", import.meta.url);
    moduleUrl.search = new URL(import.meta.url).search;
    script.src = moduleUrl.href;
    doc.head.append(script);
    popup.opener = null;
    popup.focus();
    return true;
  } catch (error) {
    console.error("Could not open infrastructure viewer", error);
    popup.close();
    return false;
  }
}

function attachInfrastructureEvents(diagram, graph) {
  attachInfrastructurePan(diagram, graph);
  graph.addEventListener("click", event => {
    const node = event.target?.closest?.("[data-infra-node]");
    if (!node) return;
    event.stopPropagation();
    setInfrastructureSelection(diagram, Number(node.dataset.infraNode));
  });
  graph.addEventListener("keydown", event => {
    const node = event.target?.closest?.("[data-infra-node]");
    if (node && (event.key === "Enter" || event.key === " ")) {
      event.preventDefault(); event.stopPropagation();
      setInfrastructureSelection(diagram, Number(node.dataset.infraNode));
    } else if (event.key === "Escape") {
      resetInfrastructureMode(diagram);
      renderInfrastructureFocus(diagram, infrastructureControllers.get(diagram));
    }
  });
  diagram.querySelector("[data-infra-fullscreen]")?.addEventListener("click", () => {
    if (infrastructureFullscreenSession?.diagram === diagram) infrastructureFullscreenSession.close();
    else openInfrastructureFullscreen(diagram);
  });
  diagram.querySelector("[data-infra-popout]")?.addEventListener("click", () => {
    if (!openInfrastructureWindow(diagram)) {
      const status = diagram.querySelector("[data-infra-status]");
      if (status) status.textContent = diagram.dataset.infraWindowError || "Could not open a new window. Allow popups for this site.";
    }
  });
  diagram.querySelector("[data-infra-clear]")?.addEventListener("click", () => {
    resetInfrastructureMode(diagram);
    renderInfrastructureFocus(diagram, infrastructureControllers.get(diagram));
  });
  diagram.querySelector("[data-infra-animation]")?.addEventListener("click", () => {
    diagram.dataset.infraAnimated = String(diagram.dataset.infraAnimated !== "true");
    renderInfrastructureFocus(diagram, infrastructureControllers.get(diagram));
  });
  diagram.querySelector("[data-infra-mode]")?.addEventListener("change", () => {
    resetInfrastructureMode(diagram);
    renderInfrastructureFocus(diagram, infrastructureControllers.get(diagram));
  });
  diagram.querySelector("[data-infra-filter]")?.addEventListener("change", () => {
    renderInfrastructureFocus(diagram, infrastructureControllers.get(diagram));
  });
  diagram.querySelector("[data-infra-png]")?.addEventListener("click", async event => {
    const button = event.currentTarget;
    if (button.disabled) return;
    button.disabled = true;
    button.setAttribute("aria-busy", "true");
    try {
      await exportInfrastructurePng(diagram);
    } catch (error) {
      const status = diagram.querySelector("[data-infra-status]");
      if (status) status.textContent = diagram.dataset.infraPngError || "Could not export PNG";
      console.error("Infrastructure PNG export failed", error);
    } finally {
      button.removeAttribute("aria-busy");
      button.disabled = !diagram.querySelector(".infrastructure-diagram__graph svg");
    }
  });
  const saveZoom = () => diagram.dispatchEvent(new CustomEvent("infrastructure:zoom-change", {
    bubbles: true,
    detail: { sourceLine: Number(diagram.dataset.sourceLine), zoom: Number(diagram.dataset.infraZoom) },
  }));

  diagram.querySelector("[data-infra-fit]")?.addEventListener("click", () => {
    diagram.dataset.infraFit = String(diagram.dataset.infraFit !== "true");
    updateInfrastructureZoom(diagram, infrastructureControllers.get(diagram));
  });
  for (const button of diagram.querySelectorAll("[data-infra-zoom-step]")) button.addEventListener("click", () => {
    diagram.dataset.infraFit = "false";
    const step = Number(button.dataset.infraZoomStep);
    const transient = Number(diagram.dataset.infraWheelRatio) * 100;
    const current = Number.isFinite(transient) && transient > 0
      ? Math.round(transient / 5) * 5 : (Number(diagram.dataset.infraZoom) || 100);
    delete diagram.dataset.infraWheelRatio;
    diagram.dataset.infraZoom = String(step === 0 ? 100 : current + step);
    updateInfrastructureZoom(diagram, infrastructureControllers.get(diagram));
    saveZoom();
  });
  diagram.querySelector("[data-infra-zoom-range]")?.addEventListener("input", event => {
    diagram.dataset.infraFit = "false";
    delete diagram.dataset.infraWheelRatio;
    diagram.dataset.infraZoom = event.currentTarget.value;
    updateInfrastructureZoom(diagram, infrastructureControllers.get(diagram));
  });
  diagram.querySelector("[data-infra-zoom-range]")?.addEventListener("change", saveZoom);
  let wheelDelta = 0;
  let wheelPointer = null;
  let wheelScheduled = false;
  graph.addEventListener("wheel", event => {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const pixels = event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? Math.max(1, graph.clientHeight) : 1);
    if (!Number.isFinite(pixels) || pixels === 0) return;
    wheelDelta += pixels;
    wheelPointer = { clientX: event.clientX, clientY: event.clientY };
    if (wheelScheduled) return;
    wheelScheduled = true;
    graph.ownerDocument.defaultView.requestAnimationFrame(() => {
      wheelScheduled = false;
      const delta = wheelDelta;
      wheelDelta = 0;
      const active = infrastructureControllers.get(diagram);
      const svg = active?.svg;
      if (!svg?.isConnected || !graph.clientWidth) return;
      const box = svg.getAttribute("viewBox")?.trim().split(/[ ,]+/).map(Number);
      const natural = box?.length === 4 ? box[2] : 0;
      if (!Number.isFinite(natural) || natural <= 0) return;
      const styles = getComputedStyle(graph);
      const available = Math.max(1, graph.clientWidth - parseFloat(styles.paddingLeft || 0) - parseFloat(styles.paddingRight || 0) - 4);
      const view = diagram.classList.contains("infrastructure-diagram--scroll") ? "scroll" : "fit";
      const base = infrastructureZoomWidth(natural, available, view, 100);
      const ratio = infrastructureWheelZoomRatio(svg.getBoundingClientRect().width, base, delta);
      if (!ratio) return;
      diagram.dataset.infraWheelRatio = String(ratio);
      diagram.dataset.infraFit = "false";
      updateInfrastructureZoom(diagram, active, wheelPointer);
    });
  }, { passive: false });
  diagram.querySelector("[data-infra-nodes]")?.addEventListener("change", event => {
    if (setInfrastructureNodeDensity(diagram, event.currentTarget.value)) {
      diagram.dispatchEvent(new CustomEvent("infrastructure:render", { bubbles: true }));
    }
  });
  diagram.querySelector("[data-infra-density]")?.addEventListener("change", event => {
    if (setInfrastructureLayoutDensity(diagram, event.currentTarget.value)) {
      diagram.dispatchEvent(new CustomEvent("infrastructure:render", { bubbles: true }));
    }
  });
  graph.addEventListener("scroll", () => updateInfrastructureMinimap(diagram, infrastructureControllers.get(diagram)), { passive: true });
  diagram.querySelector("[data-infra-minimap]")?.addEventListener("click", event => {
    const rect = event.currentTarget.getBoundingClientRect();
    graph.scrollLeft = Math.max(0, (event.clientX - rect.left) / rect.width * graph.scrollWidth - graph.clientWidth / 2);
    graph.scrollTop = Math.max(0, (event.clientY - rect.top) / rect.height * graph.scrollHeight - graph.clientHeight / 2);
  });
}

export function hydrateInfrastructureSvg(diagram) {
  if (diagram.dataset?.infraInteractive === "false") return;
  const graph = diagram.querySelector(".infrastructure-diagram__graph");
  const svg = graph?.querySelector?.("svg");
  const model = edgeMetadata(diagram);
  if (!svg || !model) return;
  const old = infrastructureControllers.get(diagram);
  if (old?.svg === svg) { renderInfrastructureFocus(diagram, old); updateInfrastructureZoom(diagram, old); return; }
  const miniPanel = diagram.querySelector("[data-infra-minimap]");
  if (miniPanel) { miniPanel.replaceChildren(); delete miniPanel.dataset.infraSvg; }
  const nodes = new Map();
  for (const node of svg.querySelectorAll("g.node")) {
    const index = mermaidNodeIndex(node, model.names.length);
    if (index < 0 || nodes.has(index)) continue;
    node.dataset.infraNode = String(index);
    node.setAttribute("role", "button");
    node.setAttribute("tabindex", "0");
    node.setAttribute("aria-label", (diagram.dataset.infraNodeMessage || "Show connections for {name}").replace("{name}", model.names[index]));
    nodes.set(index, node);
  }
  if (!nodes.size) return;
  const svgEdges = bindSvgEdges(svg, model.edges);
  const controller = { ...model, svg, nodes, svgEdges };
  infrastructureControllers.set(diagram, controller);
  if (!old) attachInfrastructureEvents(diagram, graph);
  const png = diagram.querySelector("[data-infra-png]");
  if (png) png.disabled = false;
  renderInfrastructureFocus(diagram, controller);
  updateInfrastructureZoom(diagram, controller);
}

export function finalizeInfrastructureSvg(root) {
  for (const diagram of root.querySelectorAll(".infrastructure-diagram")) {
    const svg = diagram.querySelector(".infrastructure-diagram__graph svg");
    if (!svg) continue;
    const box = svg.getAttribute("viewBox")?.trim().split(/[ ,]+/).map(Number);
    const width = box?.length === 4 && Number.isFinite(box[2]) && box[2] > 0 ? box[2] : 0;
    if (width) svg.style.setProperty("--infra-natural-width", `${Math.ceil(width)}px`);
    hydrateInfrastructureSvg(diagram);
  }
}

const MESSAGE_KEYS = {
  tooManyLines: ["infrastructure.error.tooManyLines", "Too many lines (max. 500)."],
  longLine: ["infrastructure.error.longLine", "Line too long (max. 800 characters)."],
  missingTitle: ["infrastructure.error.missingTitle", "Enter a diagram title."],
  invalidDirection: ["infrastructure.error.invalidDirection", "Direction must be auto, LR, RL, TB, or BT."],
  invalidView: ["infrastructure.error.invalidView", "View must be fit or scroll."],
  invalidNodes: ["infrastructure.error.invalidNodes", "Node size must be auto, compact, or full."],
  invalidDensity: ["infrastructure.error.invalidDensity", "Density must be auto, tight, normal, or loose."],
  invalidEngine: ["infrastructure.error.invalidEngine", "Engine must be elk or dagre."],
  invalidZoom: ["infrastructure.error.invalidZoom", "Zoom must be 40-250 in steps of 5 (e.g. zoom: 90)."],
  invalidAdvancedOption: ["infrastructure.error.invalidAdvancedOption", "Use advanced_servers: yes/no or advanced_connections: yes/no."],
  invalidPrintHosts: ["infrastructure.error.invalidPrintHosts", "Use print-hosts: yes or no."],
  invalidSelector: ["infrastructure.error.invalidSelector", "Unknown group selector: {name}."],
  emptySelector: ["infrastructure.error.emptySelector", "No groups match selector: {name}."],
  invalidLinkStyle: ["infrastructure.error.invalidLinkStyle", "Invalid line style. Use [color=blue, width=3, line=dashed, type=monitoring]."],
  invalidConnection: ["infrastructure.error.invalidConnection", "Invalid connection (use A -> B, A <-> B, A ~> B, or * ~> Logs)."],
  tooManyConnections: ["infrastructure.error.tooManyConnections", "Too many connections (max. 500)."],
  invalidLine: ["infrastructure.error.invalidLine", "Use Group: hostnames or Group -> Group (also supports comma lists and *)."],
  invalidName: ["infrastructure.error.invalidName", "Invalid group name."],
  invalidType: ["infrastructure.error.invalidType", "Unknown group type."],
  duplicateGroup: ["infrastructure.error.duplicateGroup", "Group is defined more than once."],
  tooManyGroups: ["infrastructure.error.tooManyGroups", "Too many groups (max. 40)."],
  tooManyHosts: ["infrastructure.error.tooManyHosts", "Too many hosts in a group (max. 400)."],
  tooManyTotalHosts: ["infrastructure.error.tooManyTotalHosts", "Too many hosts in the diagram (max. 2000)."],
  missingHosts: ["infrastructure.error.missingHosts", "Enter hostnames or a count (for example 2x)."],
  invalidRange: ["infrastructure.error.invalidRange", "Invalid hostname range. Use app{1..8}.local or app1.local - app8.local."],
  invalidHost: ["infrastructure.error.invalidHost", "Invalid hostname."],
  duplicateHost: ["infrastructure.error.duplicateHost", "Hostname repeated within a group."],
  countMismatch: ["infrastructure.error.countMismatch", "Declared count does not match the hostname list."],
  unknownGroup: ["infrastructure.error.unknownGroup", "Connection points to an undefined group: {name}."],
  noGroups: ["infrastructure.error.noGroups", "Add at least one group."],
};

export function renderInfrastructureBlock(source, sourceLine = 1, translate = (_key, params, fallback) =>
  fallback.replace(/\{([a-zA-Z0-9_]+)\}/g, (_, key) => String(params[key] ?? `{${key}}`))) {
  const model = parseInfrastructure(source);
  const tr = (key, fallback, params = {}) => translate(key, params, fallback);
  const line = Number.isSafeInteger(sourceLine) && sourceLine > 0 ? sourceLine : 1;
  if (model.errors.length) {
    const errors = model.errors.slice(0, 12).map(error => {
      const [key, fallback] = MESSAGE_KEYS[error.code] || MESSAGE_KEYS.invalidLine;
      const msg = tr(key, fallback, { name: error.name || "" });
      return `<li>${escapeHtml(tr("infrastructure.line", "Line {line}", { line: error.line }))}: ${escapeHtml(msg)}</li>`;
    }).join("");
    return `<section class="infrastructure-diagram infrastructure-diagram--error preview-source-line" data-source-line="${line}"><strong>${escapeHtml(tr("infrastructure.errors", "Infrastructure diagram: fix the definition"))}</strong><ul>${errors}</ul><pre><code>${escapeHtml(source)}</code></pre></section>`;
  }
  const total = model.groups.reduce((sum, group) => sum + group.count, 0);
  const names = escapeHtml(JSON.stringify(model.groups.map(group => group.name)));
  const edges = escapeHtml(JSON.stringify(model.links.map(link => ["<-", "<--"].includes(link.kind) ? [link.toIndex, link.fromIndex] : [link.fromIndex, link.toIndex])));
  const topology = escapeHtml(JSON.stringify({ groups: model.groups.map(g => ({ name: g.name, type: g.type, hosts: g.hosts, patterns: g.patterns, count: g.count })), links: model.links }));
  const inventory = model.groups.map(group => {
    const hostList = group.hosts.length
      ? `<ul>${group.hosts.map(host => `<li><code>${escapeHtml(host)}</code></li>`).join("")}</ul>`
      : `<p>${escapeHtml(tr("infrastructure.unnamed", "Hostnames not specified"))}</p>`;
    return `<div class="infrastructure-diagram__group infrastructure-diagram__group--${group.type}"><div class="infrastructure-diagram__group-heading"><strong>${escapeHtml(group.name)}</strong><span>${group.count}</span></div>${hostList}</div>`;
  }).join("");
  return `<section class="infrastructure-diagram${model.view === "scroll" ? " infrastructure-diagram--scroll" : ""} preview-source-line" data-source-line="${line}" data-infra-direction="${escapeHtml(model.direction)}" data-infra-groups="${model.groups.length}" data-infra-nodes="${escapeHtml(model.nodes)}" data-infra-configured-nodes="${escapeHtml(model.nodes)}" data-infra-effective-nodes="${infrastructureNodeDensity(model)}" data-infra-engine="${escapeHtml(model.engine)}" data-infra-density="${escapeHtml(model.density)}" data-infra-configured-density="${escapeHtml(model.density)}" data-infra-effective-density="${effectiveInfrastructureDensity(model)}" data-infra-zoom="${model.zoom}" data-infra-configured-zoom="${model.zoom}" data-infra-print-hosts="${model.printHosts}" data-infra-names="${names}" data-infra-edges="${edges}" data-infra-topology="${topology}" data-infra-hint="${escapeHtml(tr("infrastructure.focusHint", "Click a block to highlight connections"))}" data-infra-path-start="${escapeHtml(tr("infrastructure.pathStart", "Select the starting node"))}" data-infra-path-end="${escapeHtml(tr("infrastructure.pathEnd", "Select the destination node"))}" data-infra-path-missing="${escapeHtml(tr("infrastructure.pathMissing", "No directed path for the selected filter"))}" data-infra-failure-hint="${escapeHtml(tr("infrastructure.failureHint", "Select a failed node"))}" data-infra-potential="${escapeHtml(tr("infrastructure.potential", "potentially affected groups"))}" data-infra-unnamed="${escapeHtml(tr("infrastructure.unnamed", "Hostnames not specified"))}" data-infra-selected-message="${escapeHtml(tr("infrastructure.focusSelected", "{name}: {count} connections"))}" data-infra-png-error="${escapeHtml(tr("infrastructure.pngFailed", "Could not export PNG"))}" data-infra-node-message="${escapeHtml(tr("infrastructure.focusNode", "Show connections for {name}"))}" data-infra-close-window="${escapeHtml(tr("infrastructure.closeWindow", "Close window"))}" data-infra-window-error="${escapeHtml(tr("infrastructure.windowBlocked", "Could not open a new window. Allow popups for this site."))}">`
    + `<header class="infrastructure-diagram__header"><span class="infrastructure-diagram__eyebrow">${escapeHtml(tr("infrastructure.kind", "Infrastructure"))}</span>`
    + `<strong class="infrastructure-diagram__title">${escapeHtml(model.title || tr("infrastructure.defaultTitle", "Server topology"))}</strong>`
    + `<div class="infrastructure-diagram__header-actions"><div class="infrastructure-diagram__view-actions"><button type="button" class="infrastructure-diagram__tool" data-infra-fullscreen data-infra-open-label="${escapeHtml(tr("infrastructure.fullscreen", "Fullscreen"))}" data-infra-close-label="${escapeHtml(tr("infrastructure.exitFullscreen", "Exit fullscreen"))}" aria-label="${escapeHtml(tr("infrastructure.fullscreen", "Fullscreen"))}" title="${escapeHtml(tr("infrastructure.fullscreen", "Fullscreen"))}" aria-pressed="false">${escapeHtml(tr("infrastructure.fullscreen", "Fullscreen"))}</button>`
    + `<button type="button" class="infrastructure-diagram__tool" data-infra-popout title="${escapeHtml(tr("infrastructure.newWindow", "New window"))}">${escapeHtml(tr("infrastructure.newWindow", "New window"))}</button></div>`
    + `<button type="button" class="infrastructure-diagram__tool" data-infra-png title="${escapeHtml(tr("infrastructure.exportPng", "Download PNG"))}" disabled>${escapeHtml(tr("infrastructure.exportPng", "Download PNG"))}</button></div></header>`
    + `<div class="infrastructure-diagram__tools"><span class="infrastructure-diagram__focus-status" data-infra-status role="status" aria-live="polite">${escapeHtml(tr("infrastructure.focusHint", "Click a block to highlight connections"))}</span>`
    + `<label class="infrastructure-diagram__control">${escapeHtml(tr("infrastructure.mode", "Mode"))} <select data-infra-mode><option value="focus">${escapeHtml(tr("infrastructure.modeFocus", "Connections"))}</option><option value="path">${escapeHtml(tr("infrastructure.modePath", "A → B path"))}</option><option value="failure">${escapeHtml(tr("infrastructure.modeFailure", "Failure impact"))}</option></select></label>`
    + `<label class="infrastructure-diagram__control">${escapeHtml(tr("infrastructure.filter", "Links"))} <select data-infra-filter><option value="all">${escapeHtml(tr("infrastructure.all", "All"))}</option>${LINK_CATEGORIES.map(key => `<option value="${key}">${escapeHtml(tr(`infrastructure.category.${key}`, key))}</option>`).join("")}</select></label>`
    + `<label class="infrastructure-diagram__control">${escapeHtml(tr("infrastructure.nodes", "Nodes"))} <select data-infra-nodes><option value="auto"${model.nodes === "auto" ? " selected" : ""}>${escapeHtml(tr("infrastructure.nodesAuto", "Auto"))}</option><option value="compact"${model.nodes === "compact" ? " selected" : ""}>${escapeHtml(tr("infrastructure.nodesCompact", "Compact"))}</option><option value="full"${model.nodes === "full" ? " selected" : ""}>${escapeHtml(tr("infrastructure.nodesFull", "Detailed"))}</option></select></label>`
    + (model.engine === "dagre" ? `<label class="infrastructure-diagram__control">${escapeHtml(tr("infrastructure.density", "Spacing"))} <select data-infra-density><option value="auto"${model.density === "auto" ? " selected" : ""}>${escapeHtml(tr("infrastructure.densityAuto", "Auto"))}</option><option value="tight"${model.density === "tight" ? " selected" : ""}>${escapeHtml(tr("infrastructure.densityTight", "Tight"))}</option><option value="normal"${model.density === "normal" ? " selected" : ""}>${escapeHtml(tr("infrastructure.densityNormal", "Normal"))}</option><option value="loose"${model.density === "loose" ? " selected" : ""}>${escapeHtml(tr("infrastructure.densityLoose", "Loose"))}</option></select></label>` : "")
    + `<div class="infrastructure-diagram__zoom"><button type="button" class="infrastructure-diagram__tool" data-infra-zoom-step="-10" aria-label="${escapeHtml(tr("infrastructure.zoomOut", "Zoom out"))}">−</button><input type="range" min="40" max="250" step="5" value="${model.zoom}" data-infra-zoom-range aria-label="${escapeHtml(tr("infrastructure.zoomScale", "Diagram scale"))}"><output data-infra-zoom-label>${model.zoom}%</output><button type="button" class="infrastructure-diagram__tool" data-infra-zoom-step="10" aria-label="${escapeHtml(tr("infrastructure.zoomIn", "Zoom in"))}">+</button><button type="button" class="infrastructure-diagram__tool" data-infra-zoom-step="0">${escapeHtml(tr("infrastructure.zoomReset", "100%"))}</button><button type="button" class="infrastructure-diagram__tool" data-infra-fit aria-pressed="false" title="${escapeHtml(tr("infrastructure.fitScreenHint", "Fit the entire diagram to the visible area"))}">${escapeHtml(tr("infrastructure.fitScreen", "Fit all"))}</button></div>`
    + `<button type="button" class="infrastructure-diagram__tool" data-infra-animation aria-pressed="false">${escapeHtml(tr("infrastructure.animate", "Animate flow"))}</button>`
    + `<button type="button" class="infrastructure-diagram__tool" data-infra-clear hidden>${escapeHtml(tr("infrastructure.clear", "Clear selection"))}</button></div>`
    + `<div class="mermaid infrastructure-diagram__graph">${escapeHtml(infrastructureMermaid(model))}</div>`
    + `<div class="infrastructure-diagram__canvas-footer"><div class="infrastructure-diagram__stats">`
    + `<span class="infrastructure-diagram__stat">${escapeHtml(tr("infrastructure.groups", "Groups"))}: <b>${model.groups.length}</b></span>`
    + `<span class="infrastructure-diagram__stat">${escapeHtml(tr("infrastructure.hosts", "Hosts"))}: <b>${total}</b></span></div>`
    + `<div class="infrastructure-diagram__minimap" data-infra-minimap title="${escapeHtml(tr("infrastructure.minimap", "Minimap: click to navigate"))}"></div></div>`
    + (model.advancedConnections ? `<aside class="infrastructure-diagram__details" data-infra-details hidden></aside>` : "")
    + `<details class="infrastructure-diagram__inventory"${model.advancedServers ? "" : " hidden"}><summary>${escapeHtml(tr("infrastructure.showHosts", "Show hostname inventory"))}</summary><div class="infrastructure-diagram__inventory-grid">${inventory}</div></details>`
    + `</section>`;
}
