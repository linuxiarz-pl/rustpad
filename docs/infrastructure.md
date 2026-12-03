# Infrastructure diagrams (`infra`)

This is the complete reference for the RustPad `infra` fenced block, available in the editor preview, on public Pages, and in PDF export. It is project documentation, **not a note in RustPad**. The editor inserts an `infra` template via **More > Infrastructure diagram**; no help modal or help button is added to the editor or the preview.

## Quick start

Use a Markdown fenced block with the `infra` language identifier:

````markdown
```infra
title: Production infrastructure
direction: auto
view: scroll
node-size: compact
engine: dagre
density: tight
zoom: 90
print-hosts: yes
advanced_servers: yes
advanced_connections: yes

Clients[client]: client{1..2}.example.local
WAF[security]: waf{1..2}.example.local
HAProxy[proxy]: haproxy{1..10}.example.local
Apps[app]: app{1..8}.example.local
MySQL[database]: mysql{1..2}.example.local
Logs[logging]: graylog.example.local
Monitor[monitoring]: prom.example.local

Clients -> WAF: HTTPS [type=traffic]
WAF => HAProxy: TLS 443 [type=traffic, color=green, width=4]
HAProxy -> Apps: HTTP [type=traffic]
Apps -> MySQL: SQL [type=traffic]
@app ~> Monitor: metrics [type=monitoring, line=dashed]
* ..> Logs: syslog [type=logging, color=orange]
HAProxy -x> MySQL: forbidden direct SQL [type=security]
```
````

Each named group is rendered as **one diagram node**, even if it includes many hosts. Full host lists can be enabled in node details and in the inventory below the diagram using the independent `advanced_*` directives (both off by default).

## Directives and defaults

| Directive | Accepted values | Effect |
| --- | --- | --- |
| `title:` | Text, max. 120 characters | Optional diagram heading. |
| `direction:` | `auto`, `LR`, `RL`, `TB`, `BT` | Responsive, left-to-right, right-to-left, top-to-bottom, or bottom-to-top. The default is `LR`. |
| `view:` | `fit`, `scroll` | Fit to the available preview width (default) or show the diagram at natural size with scrolling. |
| `node-size:` | `auto`, `compact`, `full` | How much text appears inside each node. Default: `auto`. |
| `engine:` | `elk`, `dagre` | Mermaid layout engine. Default: **`elk`**. `layout-engine:` is an alias. |
| `density:` | `auto`, `tight`, `normal`, `loose` | Node padding, font size, and spacing between nodes/ranks, **only with `engine: dagre`**. Ignored with ELK. Default: `auto`. |
| `zoom:` | `40` to `250`, steps of `5`; optional `%` suffix | Initial diagram zoom, saved in the note; default: `100`. Example: `zoom: 90`. |
| `advanced_servers:` | `yes`, `no` and boolean synonyms | Show the expandable hostname inventory below the diagram. Default: `no` (hidden entirely). |
| `advanced_connections:` | `yes`, `no` and boolean synonyms | Show the selected node details and connections panel. Default: `no`; diagram highlighting stays available. |
| `print-hosts:` | `yes`, `no` and boolean synonyms | Expand the host inventory in exported PDFs. Default: `no`. |
| `expand-hosts-in-print:` | Same values as `print-hosts` | Alternative syntax for `print-hosts`. |

`advanced_servers` and `advanced_connections` are independent and both disabled by default, leaving only the diagram without the hostname inventory or node details panel. The spelling aliases `advenced_servers` and `advenced_connections` are also accepted. PDF `print-hosts` works independently of `advanced_servers`.

`title`, `direction`, `view`, and `node-size` work with both layout engines. In particular:

- `node-size: compact` produces single-line labels with the group name and host count. `full` also adds a host summary. `auto` selects compact when there are at least 10 groups **or** 24 expanded links.
- The default **ELK** engine computes its own node and rank spacing; the **Spacing** toolbar control is absent and `density:` is ignored. Configure `engine: dagre` to reveal **Spacing** and enable the spacing profiles. With Dagre, `density: tight` reduces actual layout dimensions and reroutes links; `normal` and `loose` increase spacing, while `auto` selects tight for topologies with at least 10 groups or 24 links.
- `zoom` scales the complete diagram independently of node text and layout. The zoom percentage is based on the natural SVG width in `scroll` mode or the fitted width in `fit` mode. It is not a percentage of the surrounding page width in scroll mode.

For large topologies, start with `node-size: compact` and `zoom: 90`; when using Dagre, also try `density: tight`. `view: fit` fits the diagram to the preview width; use **Fit all** next to zoom to fit both the width and height.

### Saving zoom for everyone

The directive **`zoom: 90`** is persisted in Markdown. Every person opening the diagram (including a public Page visitor) initially sees 90%. When somebody who can **edit the note** changes zoom using the diagram buttons or releases the slider, RustPad updates or inserts the `zoom:` directive in that specific fenced block. The change follows the normal collaborative autosave path. In public/read-only views, manual zoom only affects that viewer's current view; it does not modify the source. Editing the directive directly has the same effect as using the controls. The 100% reset button saves `zoom: 100` when editing is permitted.

The slider runs from 40% to 250% in 5% increments; +/- buttons move by 10%.

## Fullscreen and separate window (0.2.103)

**Fullscreen**, **New window**, and **Download PNG** are grouped at the **upper-right corner** of the diagram header, above the filter/zoom toolbar. In fullscreen and the standalone viewer, compact icon controls remain at the upper-right corner.

The **Groups / Hosts** counters are in the lower left, directly opposite the minimap on the lower right, not in the diagram header.

- **Fullscreen** displays only the diagram on the available screen, without the editor, header or host inventory. It starts with **Fit all**. Use +/-, the slider, **Ctrl + wheel / pinch** zoom centered on the pointer, drag to pan, or click the minimap. Exit with **Exit fullscreen** or **Escape**. If the native Fullscreen API is blocked, the diagram expands to the browser viewport instead.
- **New window** opens a separate, resizable viewer containing only the diagram and compact controls. Zoom, panning, minimap and node selection remain usable. Close it with **Close window**; allow popups for the site if required.
- Closing fullscreen restores the previous preview fitting mode; normal edit permissions still govern whether toolbar zoom changes update `zoom:` in Markdown. Zoom in a separate window is temporary and does not change the document.

## Groups, host lists, and types

Declare nodes as `Group: hostnames` or `Group[type]: hostnames`:

```infra
Web[app]: web01.local, web02.local
API[app]: api{01..08}.local
Cache[cache]: cache1.local - cache4.local
Workers[compute]: 3x
DB[database]: 2x db{1..2}.local
```

Supported host syntax:

- Comma-separated hostnames: `web01.local, web02.local`.
- Numeric range in braces: `app{1..8}.local`; leading zeros are preserved, e.g. `{01..08}`.
- Range with endpoints: `web01.local - web08.local`.
- Count without hostnames: `3x`.
- Declared count plus hostnames: `3x web{1..3}.local`; the numbers must agree.

Available group types (node colors and selector categories):

`network`, `proxy`, `cache`, `app`, `database`, `storage`, `monitoring`, `logging`, `backup`, `security`, `messaging`, `dns`, `compute`, `client`, `cloud`, `external`, `ci`, `identity`, `analytics`, `other`.

If `[type]` is omitted, RustPad attempts to infer the type from the group name; unknown names use `other`. Group names must be unique (case-insensitive). Explicit types are recommended when using selectors or consistent colors.

## Connections and operators

Use `Source OPERATOR Target`, optionally followed by `: description` and `[style]`. Nodes must be defined before the diagram is validated.

| Operator | Meaning |
| --- | --- |
| `->`, `-->` | Forward solid arrow. |
| `<-`, `<--` | Reverse solid arrow. |
| `<->`, `<-->` | Bidirectional solid arrow. |
| `=>`, `==>` | Thick forward arrow. |
| `<=>`, `<==>` | Thick bidirectional arrow. |
| `--`, `---` | Plain line without arrows. |
| `==`, `===` | Thick undirected line. |
| `~>`, `-.->` | Dashed forward arrow. |
| `<~>`, `<-.->` | Dashed bidirectional connection. |
| `~~`, `-.-` | Dashed line without arrows. |
| `..>`, `<..>`, `..` | Dotted directed, bidirectional, or undirected connection. |
| `-x>`, `--x` | Blocked/forbidden connection. Visual only in path and impact calculations. |
| `-o>`, `--o` | Circle endpoint, e.g. optional connection. |

Examples:

```infra
A[app]: app.local
B[database]: db.local
C[cache]: cache.local
D[monitoring]: monitor.local
E[logging]: logs.local
A -> B: SQL 3306
A -> B, C: TCP
B, C ~> D: metrics [type=monitoring]
@app ~> D: health check
* ..> E: syslog [type=logging]
A -x> E: forbidden [type=security, color=red]
```

Chaining works (`A -> B -> C`); for chained connections, the label and style apply to the **last** connection. Comma-separated sources and targets expand into pairs. `@app`, `@database` etc. select all groups of the named type; `*` selects all groups. Automatically expanded selector/wildcard links skip self-links; explicitly written self-links are allowed.

Blocked connections `-x>` and `--x` remain visible in the graph and filters, but they are **excluded from shortest-path and failure-impact analysis**. They do not configure real firewall rules.

## Link styles and categories

Attach validated properties in brackets at the end of the connection line:

```infra
A -> B: HTTP [type=traffic, color=blue, width=3, line=dashed]
```

| Key | Accepted values |
| --- | --- |
| `color` | `red`, `green`, `blue`, `yellow`, `orange`, `purple`, `cyan`, `teal`, `gray`/`grey`, `pink`, `black`, or hex `#RGB` / `#RRGGBB`. |
| `width` | Integer `1` to `6` (pixels). |
| `line` or `pattern` | `solid`, `dashed`, `dotted`. |
| `type` or `category` | One of the relationship categories below. |

Link categories: `traffic`, `monitoring`, `logging`, `backup`, `replication`, `storage`, `security`, `management`, `other`.

The `type=traffic` on a link is distinct from a node's `[app]` group type. When a link has no explicit category, RustPad infers one conservatively from its label and target group. Add an explicit `[type=...]` for reliable filters and analyses. Arbitrary CSS or code is not executed.

## Diagram controls and analysis

- **Connections (focus):** select a node to highlight adjacent links and groups; select it again or clear the selection to return to the whole graph.
- **A to B path:** select start and end nodes to display a shortest directed path by number of links, respecting the chosen link-category filter.
- **Failure impact:** select a failed group to estimate reverse dependencies. This is a graph approximation, not an actual incident/SLA measurement; the default impact categories are traffic, replication and storage.
- **Links filter:** show one category of links; it also affects path and impact analyses.
- **Nodes / Spacing:** the **Nodes** selector changes label detail in both engines. **Spacing** is shown **only with `engine: dagre`**, because ELK does not apply the Dagre spacing settings. In `view: fit` the diagram scales to the preview width; use `view: scroll` to compare natural gaps. These selectors affect only the current preview; to make them permanent, edit `node-size:` and `density:` in Markdown.
- **Zoom:** +/- and the slider adjust scale; authorized editors save the value to the `zoom:` directive. Read-only viewers change their own display only.
- **Ctrl + mouse wheel / trackpad pinch:** zoom smoothly around the pointer while it is over a diagram. The browser page is not zoomed; ordinary scrolling without Ctrl is unchanged. This temporary 1–400% zoom also works after **Fit all** and never overwrites the saved `zoom:` directive. Use the buttons or slider to save a default zoom instead.
- **Fit all:** one click fits the entire diagram in both axes, even below 40%. This temporary overview mode never changes `zoom:` in Markdown. Click again to restore manual zoom; using the slider or +/- exits overview. The fit recalculates on window resize. PDF export fits independently to paper.
- **Animate flow:** animate highlighted connections, respecting reduced-motion preferences.
- **Minimap:** click within the miniature diagram to navigate a scrolled topology.
- **Details and inventory:** set `advanced_connections: yes` to show host/link details on node click, and `advanced_servers: yes` to show the expandable full host inventory. Both are off by default.

Keyboard: Tab focuses diagram nodes; Enter/Space selects a node; Escape clears selection (where applicable).

## PNG export

Use **Download PNG** in the upper-right corner of any `infra` diagram (also in fullscreen and the standalone viewer) to save its graph as an individual `infra-<title>.png` file, including on public Pages. The entire graph is exported at 2× resolution in the current color theme, irrespective of zoom, Fit all, scroll position or selection. The PNG does not include controls, minimap, detail panels or the hostname inventory. Very large diagrams are downscaled to stay within browser canvas limits.

## PDF export and printing

SVG diagrams render in the editor and public preview. Export to PDF to print them. The diagram is sized to the printed page, while interactive controls, the minimap and highlights are excluded. Set `print-hosts: yes` for a host inventory in a specific diagram, or enable **PDF > Expand hosts in print mode** for all diagrams. Longer inventories can span pages. Automatic direction can adapt to print orientation.

## Limits and safety

- Up to **40 groups** and **500 expanded connections** per diagram.
- Up to **400 hosts per group** and **2,000 hosts total**.
- Up to **500 definition lines**, each at most **800 characters**.
- Invalid definitions produce validation errors annotated with the original definition line numbers.
- RustPad does not scan hosts, connect to infrastructure, probe availability, discover services, monitor incidents or implement security policies. It only visualizes the manually supplied data; failure impact is a simulated dependency analysis.

## Full example

See [the production architecture example](../examples/infrastructure-full.md) for a diagram containing network traffic, replication, backup, monitoring, logging, deploy links, blocked links, link categories, host ranges and printing controls.
