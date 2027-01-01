# RustPad

RustPad is a collaborative Markdown editor with standalone notes and workspaces.

![Three people editing one note, with a live preview](docs/screenshots/editor.png)

| Workspace with notes | Infrastructure diagram |
| :---: | :---: |
| [![Workspace with note cards](docs/screenshots/workspace.png)](docs/screenshots/workspace.png) | [![Interactive infrastructure diagram](docs/screenshots/infra.png)](docs/screenshots/infra.png) |

| Light theme | Phone |
| :---: | :---: |
| [![Editor in the light theme](docs/screenshots/editor-light.png)](docs/screenshots/editor-light.png) | [<img src="docs/screenshots/mobile.png" alt="Note preview on a phone" width="260">](docs/screenshots/mobile.png) |

## Release 0.2.115 - calmer note cards

- **Note cards:** the Transfer and Delete buttons no longer have coloured backgrounds. A light background appears on hover and keyboard focus. The table view is unchanged.

## Release 0.2.114 - addresses without limits

- **`LIMIT_EXEMPT_ADDRESSES`** switches the limits counted per address off for chosen addresses, for example a company whose people share one public address. It is empty by default. See [Addresses without limits](#addresses-without-limits).
- **LDAP and Active Directory:** when the directory is unavailable, failed logins no longer use up login attempts. Wrong passwords still do.

## Release 0.2.113 - easier start with Docker

- **Docker:** a new installation starts without changing the owner of `data` by hand, see [First start with Docker](#first-start-with-docker). RustPad still runs as the user with UID 10001. Existing installations need no changes.
- **Sharing with people:** `SHARE_CONFIRMATION_REQUIRED` is now `false` in `.env.example`, like the built-in default. With `true` and no SMTP RustPad logs a warning at startup, and the message in the sharing dialog explains what to do. Existing `.env` files work as before.
- **Password reset:** the message after sending the form no longer suggests that the link has certainly been sent. It says that the link will be sent if an account with this address exists. The answer is the same for every address, as before.

## Release 0.2.112 - installation and upgrade guide

- **Documentation:** new sections about the [first start with Docker](#first-start-with-docker), [settings to check in production](#settings-to-check-in-production), [backup](#backup) and [upgrading](#upgrading). The commands for PostgreSQL and MySQL, the HAProxy example and the test LDAP data are corrected.
- **`.env.example`:** `FRONTEND_DEBUG`, which had no effect, is replaced by `FRONTEND_LOG_LEVEL`. Existing `.env` files need no changes.
- **Alerts in notes** no longer have a thicker left edge.

## Release 0.2.111 - directory accounts

- **Linking by e-mail (`LDAP_LINK_EXISTING_BY_EMAIL`):** a linked account counts as confirmed, and the cleanup of unconfirmed accounts never removes directory accounts.
- **Earlier access ends when an account is linked:** its local password, sessions and e-mailed links stop working. If the account was never confirmed, its notes stay but become private, and their sharing and passwords are removed.
- **Passwords:** with `AUTHORIZATION_TYPE=ldap` or `ad` the server refuses password resets and changes of the e-mail address or password. Directory accounts cannot reset a password in `local` mode either.

## Release 0.2.110 - attachment space and registration limits

- **Space for attachments:** every account has 1 GB for the files in its own notes and workspaces. Notes created without an account share another 1 GB. Existing files are counted from the start; an account above the limit keeps all its files and can edit its notes, but cannot add new files. The profile shows how much space is used. See [Attachment space](#attachment-space).
- **Guest uploads:** one address can send 100 MB in 24 hours. Guest uploads are still disabled by default.
- **Registration:** registrations and lookups of taken nicknames are limited per address with `REGISTRATION_LIMIT_PER_HOUR`.
- **Deleting a workspace** now also removes the files of its archived notes from storage.
- **Configuration:** a faulty line in `.env` is reported at startup when RustPad reads the file itself.
- Migration `0041_attachment_storage_limits` adds two small tables.

## Release 0.2.109 - security fixes

- **Names in lists:** note and workspace names are escaped consistently in the workspace views and on the home page, including inside HTML attributes.
- **Deleting notes and workspaces:** sharing permissions, share links, invitations, share sessions and access tokens are now removed together with the resource, in one transaction. Migration `0038_orphaned_resource_access` removes entries left by resources deleted earlier; access to existing resources is unchanged.
- **Password-protected resources:** the title, file list and publishing details are returned only after the password is entered. The page shell shows a generic title until then, and opening a locked note no longer creates its published page.
- **Client addresses and limits:** attempt limits use the real connection address. Forwarded headers count only when they come from a trusted proxy, see [Running behind a reverse proxy](#running-behind-a-reverse-proxy).
- **Sessions:** changing the password signs out all other devices and cancels pending reset links. Session tokens are stored only as hashes; existing logins are kept. Going back to an older build signs everyone out.
- **Handing notes over and moving them:** the sender's permission is checked again when the recipient accepts, a transfer can be accepted only once and expires after 14 days. A note that gets new readers also gets new attachment addresses and its public page is switched off; the links inside the note are updated. When somebody else than the workspace owner hands a note over and the workspace keeps an archive, the original stays in that archive.
- **Note ownership** follows the account, not the nickname. Migration `0039_note_creator_accounts` assigns existing notes where the author is unambiguous; other notes are managed by the workspace owner. Migration `0040_note_transfer_rights` prepares pending transfers for the new check.
- **Directory login (LDAP/AD):** guests can no longer create or change content, except through a share link that allows editing. Public pages and read access work as before.
- **E-mail:** user text in messages is escaped and the number of messages is limited. SMTP connections are encrypted unless `SMTP_SECURITY=none` is set explicitly, see [Registration and SMTP](#registration-and-smtp).
- **Browser protection:** pages are sent with a Content-Security-Policy, and with HSTS when they are opened over HTTPS.
- **History:** quick successive saves by one person are merged into one version. Existing versions are not touched.
- **Docker:** the Garage service has no built-in keys and listens only on `127.0.0.1`. **If you use it, read [Garage](#garage) before upgrading.**

## Release 0.2.108 - selection mode: bulk transfer and move between workspaces

- **Workspace notes:** a **Select** button next to the view switch turns on selection mode in both the cards and the table view. Click notes (or **Select all**) and use the action bar to **Transfer…** them to another user or **Move…** them to another workspace. **Done** leaves selection mode.
- **Move between workspaces:** notes move with their history, files, favorites and public pages into any workspace you own or that is shared with you for editing. The same rules as deleting apply in the source workspace; a protected note can be moved only by its owner. A note whose address is already taken in the target workspace gets a unique suffix.
- New endpoints `POST /api/workspaces/{workspace}/notes/{note}/move` and `GET /api/auth/note-move-destinations`.

## Release 0.2.107 - compact note hand-over controls

- **Workspace notes:** a pending hand-over no longer widens the note. The **Awaiting …** label is now a small ⇄ icon next to the title (the recipient is shown on hover), and **Cancel transfer** is a short **Withdraw** button in place of **Transfer**, in both the cards and the table view.
- **Table view:** long note names wrap to at most two lines and long author names are shortened with an ellipsis; the full text is shown on hover. Counters, status, date and actions stay on one line, so the table no longer stretches.

## Release 0.2.106 - permanent delete for archived notes, note handover

- **Workspace archive:** the Archived notes dialog has a **Delete permanently** button next to **Restore**. After confirmation it removes the archived note together with its history and files. Only the workspace owner can do this.
- New endpoint `DELETE /api/workspaces/{workspace}/archived-notes/{note}`.
- **Note handover:** a **Hand over** action next to **Delete** sends a workspace note to another user (e-mail, directory login or nickname). The recipient gets an e-mail (when SMTP is configured) and sees it under **My notes → Notes awaiting acceptance**, where they choose their private notes or one of their workspaces, or decline. Until then the note stays with the sender, marked as pending, and the handover can be cancelled.
- New table `note_transfers` (migration 0037 for SQLite, PostgreSQL and MySQL) and endpoints `POST/DELETE /api/workspaces/{ws}/notes/{note}/transfer`, `GET /api/auth/note-transfers`, `POST /api/auth/note-transfers/{id}/accept|decline`.

## Release 0.2.105 - quoted Mermaid edge labels in infra

- **Infra/Mermaid hotfix:** generated edge labels are always wrapped in quotes, so labels containing parentheses, commas, percent signs or colons (for example `cache VIP (1 IP)`) no longer break Mermaid 12.4.1 parsing. Input syntax and existing `infra` notes remain unchanged.
- Added regression tests for edge labels with punctuation. The independent, user-specific topology diagram is **not** bundled with RustPad.
- Keeps the 0.2.104 style fix and all existing diagram features.

## Release 0.2.104 - infrastructure Mermaid rendering fix

- **Infra/Mermaid hotfix:** color-only edge styles are emitted with a neutral `stroke-opacity:1` property to avoid the Mermaid 12.4.1 lexer error for `linkStyle ... stroke:#HEX;`. Existing `infra` notes and templates need no changes. Regression tests: `node scripts/test_infrastructure.mjs`.
- Patch release based on 0.2.103; all fullscreen, separate-window and diagram explorer features remain available.

## Release 0.2.103 - fullscreen and standalone infrastructure canvas

- Infrastructure diagrams place **Fullscreen / Pełny ekran**, **New window / Nowe okno** and **Download PNG / Pobierz PNG** together at the **upper-right corner** of the diagram header, separate from the filters and zoom toolbar. Compact icon buttons stay in the top-right corner in fullscreen and separate-window viewers (also on narrow screens).
- Fullscreen opens just the SVG canvas with compact zoom controls, upper-right actions and a minimap, uses all available screen space, and closes with Escape or **Exit fullscreen**. If the browser blocks the native Fullscreen API, an in-page full-viewport fallback is used.
- **New window** opens a standalone, resizable diagram viewer (without the editor, note, host inventory or site chrome) with zoom, pointer-centered Ctrl + wheel scaling, drag-to-pan, fit-all, minimap and node selection. The graph is cloned locally; no infrastructure data is put into a URL or sent to a server. Popout zoom is local to that window.
- The **Groups / Hosts** counters sit on the left opposite the minimap on the right, rather than taking up header space, including in fullscreen and the standalone viewer.
- Opening the fullscreen view initially fits the entire graph and restores the previous preview fit/zoom mode when closed. The existing persisted `zoom:` directive and PDF/PNG behavior remain unchanged.

## Release 0.2.102 - dense infrastructure diagrams and persistent zoom

- Infrastructure uses Mermaid **ELK** by default. Set `engine: dagre` in an `infra` block to opt into Dagre and reveal the **Spacing** control. Only Dagre applies `density: auto | tight | normal | loose` to node dimensions and graph gaps; with ELK the density directive is ignored and its toolbar control is hidden. `node-size` and zoom work with either engine.
- New `zoom: 40..250` directive, in increments of five percent, sets the initial zoom for every viewer (for example `zoom: 90`). The editable note preview writes zoom control changes back to the appropriate `infra` fenced block through normal collaborative autosave; read-only/public changes are temporary.
- Ctrl + mouse wheel (or trackpad pinch) over an `infra` diagram zooms continuously around the pointer. This is a temporary view-only gesture, including after **Fit all**; the saved `zoom:` and ordinary page scrolling remain unchanged.
- Full documentation for `infra` is kept as a standalone project Markdown file: [docs/infrastructure.md](docs/infrastructure.md) / [Polish](docs/infrastructure.pl.md). The editor and preview no longer contain an infrastructure help modal or help button.
- Diagram direction switching and PDF auto-orientation remain compatible with diagram-scoped Mermaid layout configuration. Existing `infra` notes remain valid.

### `infra` PNG export

- Each rendered `infra` topology has a **Download PNG / Pobierz PNG** control in the editor preview and on public Pages. It exports the full graph, not the zoomed or scrolled viewport, with a transparent-free background matching the active theme.
- PNG files use the diagram title (`infra-<title>.png`). The export uses 2× pixels where possible, limits very large canvases, and converts Mermaid HTML labels into SVG text to avoid browser canvas security restrictions.

## Release 0.2.101 - interactive infrastructure diagrams

- Infrastructure diagrams now highlight all directly connected links and adjacent groups when a node is selected. Unrelated paths fade; a second click, Escape, or **Clear selection** restores the whole graph. Selection supports keyboard navigation (Tab, Enter, Space).
- The diagram toolbar includes optional **Animate flow**, which animates only currently highlighted links while honoring reduced-motion preferences.
- Stable Mermaid edge IDs distinguish parallel relationships between the same groups. Interactions work in the note preview and on public pages, survive responsive rerenders, and remain excluded from printed/PDF diagrams.
- All help and controls are localized in Polish and English. Existing `infra` definitions remain valid.
- Focus works per diagram on the editor preview and public pages; no selection state is written to Markdown. The interactive buttons and highlights are excluded from PDF output.

## Release 0.2.100 - mobile editor controls

- Mobile editor toolbar keeps **Upload** as a compact action inside the scrollable formatting strip instead of a full-width second row, leaving more vertical room for editing.
- The **Colors**, **Wrap**, and **Simple / Full** authorship controls stay on one line on narrow screens and no longer wrap over the editor content.
- Very narrow screens give the authorship controls the full label width while retaining horizontal access if localization makes the controls wider.

## Release 0.2.99 - editor line wrapping

- A **Wrap** switch beside author colors enables or disables soft line wrapping in the editor (like Vim `:set wrap` / `:set nowrap`).
- Wrapping is saved per note or pad in the same resource settings as author coloring, using the same owner permissions and database persistence for SQLite, PostgreSQL and MySQL.
- Authorship highlighting, line numbers, owner labels, virtualized documents and line navigation follow visual line heights when wrapping is enabled.

## Release 0.2.98 — ordered list numbering in Markdown preview

- Ordered Markdown lists now respect their explicitly written starting numbers in the preview, even when paragraphs split them into separate lists.
- Existing list rendering and nested list behavior are preserved.

## Release 0.2.97 — proportional image resize and stable PDF pagination

- Image resize controls keep the source image proportions by default. Editing width automatically updates height and editing height updates width.
- The image toolbar adds a **Keep proportions** checkbox; disabling it allows independent width/height edits and free two-axis drag resizing.
- Drag resizing now uses the image's natural aspect ratio when available instead of preserving an accidentally distorted stored size.
- PDF pagination renders movable text blocks as atomic print fragments, eliminating Chromium's thin "ghost" text artifact when headings, paragraphs, blockquotes, or definition entries move to the next page.
- Oversized text blocks still fall back to normal page splitting so long content is never clipped or forced off-page.

## Release 0.2.96 — PDF layout, inline rename and PDF tags

- Pressing Enter while renaming a note title no longer bubbles to the header copy-link shortcut.
- The More menu exposes PDF page break, header, footer, align-top, and align-center directives.
- `[PDF_PAGEBREAK]` is the canonical explicit PDF page-break tag. Legacy `[PAGEBREAK]` remains supported for existing notes.
- PDF controls are listed near the top of **More** and the menu scrolls on short viewports.
- Static assets use a build-content cache key while the application version remains `0.2.96`, so rebuilt patch packages do not reuse stale JS/CSS under the same semantic version.
- Added inline note renaming from the note editor and workspace list/table; URLs and slugs remain unchanged.
- Double-clicking the title no longer triggers the surrounding copy-link action. Successful renames show a confirmation toast; failures retain the existing error notification.
- PDF export adds header/footer directives and vertical top/center alignment, with more stable page-break handling for headings and footers.
- Mermaid export no longer leaves stale load-error messages next to successfully rendered diagrams, and failed library loads can be retried.
- Translation files are revalidated instead of being cached for 24 hours, so newly added UI strings become available after deployment.

## Release 0.2.95 — dark PDF export

- PDF export now includes a dark-mode checkbox enabled by default.
- Exported PDFs use the selected light/dark mode consistently for content, syntax highlighting, and Mermaid diagrams; colors and backgrounds are preserved automatically.
- PDF margins are selectable again (0 / 8 / 12 / 20 mm) and are applied to every page format, including 16:9 and 4:3 presentation pages.
- PDF pagination keeps short lists, short code blocks, and heading lead-ins together when possible to avoid awkward splits between pages.

## Release 0.2.94 — authentication session handling

- `GET /api/auth/session` checks the visitor's login state: `200 {"authenticated":false,"session":null}` for guests, missing/expired cookies, or logged-out users; `200 {"authenticated":true,"session":{...}}` for a valid account session. The response is never cached. Expired cookies are cleared; valid session cookies are refreshed as before.
- `GET /api/auth/me` remains a protected endpoint and returns `401` when unauthenticated. Other authenticated endpoints continue to use `401` for missing sessions.
- Frontend pages now distinguish a logged-out visitor from a server/network failure while checking the session. Session expiry clears client state once and raises the existing expiry notification; unexpected errors no longer force logout.

Run the frontend session regression tests from the project root with Node.js 22+:

```bash
node --experimental-vm-modules scripts/test_auth_session.mjs
```

## First start with Docker

```bash
cp .env.example .env
docker compose up -d --build
```

RustPad runs in the container as the user with UID 10001. The container starts as root only to create `data/db` and `data/files` and, if RustPad cannot write to them, to change the owner of these two directories (and of `data` itself, only if it is closed to other users). Their contents and the files of PostgreSQL, MySQL and Garage are not touched.

If that is not possible, for example on a network drive, the log shows the directory and the command to run. Never use `chown -R` on the whole `data` directory: databases keep their files there under their own users.

With your own `user:` for the `app` service in `docker-compose.override.yml` the container does not use root at all, and you prepare the directories yourself. This is also needed with `cap_drop: ALL`. Use `user: "10001"` for the standard account.

The application is then available on port 8200 (`RUSTPAD_PORT` in `.env`). Check it with:

```bash
curl http://127.0.0.1:8200/health
docker compose logs app
```

Docker Compose requires the `.env` file. For another database see [Database selection](#database-selection).

### Settings to check in production

| Variable | Recommendation |
| --- | --- |
| `RUSTPAD_PORT` | `127.0.0.1:8200` when the reverse proxy runs on the same host. A bare port is open on all addresses of the host, so the proxy can be bypassed |
| `PUBLIC_URL` | Your own address; it is used in e-mail links |
| `POSTGRES_PASSWORD`, `MYSQL_PASSWORD`, `MYSQL_ROOT_PASSWORD` | Your own values, also in `DATABASE_URL`, set before the first start of the database. Changing them in `.env` later does not change the password in an existing database |
| `REGISTRATION_ENABLED` | `false` by default, so nobody can create a local account. With `true` also set `ACCOUNT_CONFIRMATION_REQUIRED=true` and configure SMTP |
| `SHARE_CONFIRMATION_REQUIRED` | `true` when people should first accept an invitation. Needs SMTP; without it sharing with a person is refused and RustPad logs a warning at startup. Direct links work without SMTP |
| `SMTP_SECURITY` | See [Registration and SMTP](#registration-and-smtp), especially for port 25 |

Cookies are always marked `Secure`, so the site has to be opened over HTTPS, except on `localhost`.

### Values in `.env.example`

Some values in `.env.example` differ from the built-in defaults, which apply when a variable is missing:

| Variable | `.env.example` | Built-in |
| --- | --- | --- |
| `APP_HOST` | `0.0.0.0` | `127.0.0.1` (`0.0.0.0` in the Docker image) |
| `RUSTPAD_PORT` (Docker Compose) | `8200` | `3000` |
| `RUSTPAD_FILES_PORT` (Docker Compose) | `8201` | `3001` |
| `HTTP_COMPRESSION` | `true` | `false` |
| `ANONYMOUS_ACCESS_TOKEN_TTL_DAYS` | `3` | `7` |
| `FILE_CACHE_MAX_AGE_SECONDS` | `300` | `600` |

### Sessions and sharing

| Variable | Built-in | Meaning |
| --- | --- | --- |
| `USER_SESSION_TTL_DAYS` | `3` | A login expires after this many days without activity |
| `USER_SESSION_MAX_DAYS` | `30` | Sessions are not extended beyond this age |
| `ANONYMOUS_ACCESS_TOKEN_TTL_DAYS` | `7` | How long access to a password-protected note or workspace is remembered |
| `UNCONFIRMED_ACCOUNT_TTL_DAYS` | `3` | Unconfirmed accounts are removed after this time |
| `SHARE_CONFIRMATION_REQUIRED` | `false` | A person gets access only after accepting an invitation sent by e-mail. Requires SMTP |

## Backup

Stop the application first, so that the database and the attachments match.

```bash
docker compose stop app
```

With PostgreSQL or MySQL export the database. Skip this step for SQLite, whose file is in `data/db`.

```bash
# PostgreSQL
docker compose exec -T postgres sh -c 'pg_dump -U "$POSTGRES_USER" "$POSTGRES_DB"' > rustpad.sql

# MySQL
docker compose exec -T mysql sh -c 'mysqldump --single-transaction --no-tablespaces -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE"' > rustpad.sql
```

With Garage also run `docker compose stop garage`, and `docker compose start garage` before starting the application again. Save the settings and files, then start the application:

```bash
sudo tar czf rustpad-data.tar.gz --exclude=data/db/pgsql --exclude=data/db/mysql .env data
docker compose start app
```

Check that the SQL file is not empty. Both files contain private data and `.env` contains passwords, so store them safely.

To restore, stop the application (and Garage), move the current `data` directory aside and unpack the archive in the project directory. This restores the attachments and the SQLite database:

```bash
sudo tar xzf rustpad-data.tar.gz
```

With PostgreSQL or MySQL the archive does not contain the database. Start only the database container, `docker compose up -d postgres` or `docker compose up -d mysql`, which creates an empty database, and load the SQL file:

```bash
# PostgreSQL
docker compose exec -T postgres sh -c 'psql -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" "$POSTGRES_DB"' < rustpad.sql

# MySQL
docker compose exec -T mysql sh -c 'mysql -uroot -p"$MYSQL_ROOT_PASSWORD" "$MYSQL_DATABASE"' < rustpad.sql
```

## Upgrading

1. Make a [backup](#backup).
2. Read the release notes above. When upgrading from a version older than 0.2.109:
   - with `SMTP_PORT=25` and no `SMTP_SECURITY`, see [Registration and SMTP](#registration-and-smtp);
   - with Garage, add `GARAGE_RPC_SECRET` first, see [Garage](#garage);
   - with LDAP/AD, guests can no longer create or change content without a share link that allows editing.
3. Get the new version and start it. Use the same `--profile` and `-f` options as before.

```bash
git pull
docker compose up -d --build
docker compose logs app
```

`--build` is needed: `docker-compose.yml` and the image belong together, and the container does not start with an older image. New settings have default values, so an older `.env` keeps working. Database migrations run at startup.

An older version does not start with a database that a newer one has already migrated (`VersionMissing`). To go back, restore the backup made before the upgrade.

## Development setup

```bash
./dev.sh
```

The script creates `data/db` and `data/files`, refreshes the generated browser libraries, builds the project, and starts it with Cargo. If Cargo is unavailable, it runs `docker compose up --build` instead; the Docker build downloads the libraries in a separate stage.

## Interface languages

Frontend translations live in the top-level `lang/` directory and are embedded into the Rust binary during the build. There is no separate language manifest: every `*.json` file is discovered automatically and its `meta` block is used to populate the language selector in the profile.

```json
{
  "meta": {
    "code": "pl",
    "name": "Polish",
    "native_name": "Polski",
    "locale": "pl-PL"
  },
  "translations": {
    "common.save": "Zapisz"
  }
}
```

`lang/en.json` is the required fallback and source language. Every language file must have the same translation keys as `en.json`; invalid metadata, non-string values, duplicate codes, or mismatched keys are rejected when the embedded language catalog is initialized. To add a language, copy `lang/en.json`, translate the values, and set `meta.code`, `meta.name`, `meta.native_name`, and `meta.locale`. The filename must match `meta.code` (for example `de.json` and `"code": "de"`).

The selected interface language is stored in the browser and can be changed from the profile without reloading the page. API responses remain in their original English form; the browser client translates known messages only when presenting them in the UI.

## Workspace features

- Real-time collaborative editing over WebSocket.
- Nicknames stored in `localStorage`.
- Change authors shown in history.
- Line numbering enabled by default, with per-account preferences stored separately for each note or pad.
- The formatting toolbar can be collapsed; the state is saved per account and per note or pad.
- Signed-in users with read/write access can save personal compact view, line, font, size, authorship, and color preferences; resource-linked rows are removed with the note, pad, or account.
- Signed-in users can favorite standalone notes and workspace notes; favorites are shown only while current account, share-link, or password access still permits the resource.
- Owner color displayed next to each line.
- Image and file uploads to `data/files/pads/<id>_<token>/` or `data/files/notes/<id>_<token>/`.
- Compact attachment aliases are inserted after upload: `[file=name.ext,label]`, `[image=name.ext,alt]`, and `[video=name.ext,label]`. Video uploads can be inserted as an embedded player or a forced-download link.
- Standalone YouTube links are rendered as responsive privacy-enhanced players.
- Markdown, Mermaid and generated infrastructure topology diagram rendering.
- History with snippets, previews, and version restore.
- Alert blocks: `success`, `info`, `warning`, and `danger`.
- Table of contents generated with `[TOC]`, using headings after the marker and nesting them by level.
- Permalinks to Markdown headings, including custom heading IDs and duplicate heading names.
- Inline `@nickname` colored mentions for active account owners and users directly granted access to a note/pad.
- Mentioned users are listed below the participant/author badges with a count of matching mentions; repeated clicks jump to the next occurrence and cycle through them in editor, split, or preview views.
- Indented fenced code blocks shift their whole preview block rather than just the code text.
- Optional line numbers in fenced code blocks.
- PDF export with selectable A5/A4/A3, Letter, 16:9, and 4:3 page formats; optional color/background preservation keeps syntax highlighting, alerts, quotes, highlights, and table styling; `[PDF_PAGEBREAK]` creates an explicit hard PDF page break while `---` remains a normal Markdown horizontal rule.

## PDF export and page breaks

Use the **PDF** button in the editor header to choose the page format and margins, then generate a browser-native PDF print view. The export supports A5/A4/A3, Letter, 16:9, and 4:3 layouts. Syntax highlighting, alerts, quotes, highlighted text, table headers, inline code, links, and other styled Markdown elements keep their colors and backgrounds automatically. The exporter re-applies Highlight.js to the print copy and uses print-safe light/dark palettes so code colors do not depend on the editor theme. The end of the exported document includes one subtle localized RustPad footer.

A Markdown line containing only `[PDF_PAGEBREAK]` creates an explicit page break during PDF export. Existing `[PAGEBREAK]` markers remain supported for backwards compatibility. Insert it from **More → Page break (PDF)** or with `Ctrl/Cmd+Enter`. A normal `---` remains a Markdown horizontal rule and no longer forces a new PDF page.

PDF layout directives can reserve document-level slots and change vertical alignment:

- `[PDF_HEADER]` moves the next Markdown block into a header pinned to the top of the first PDF page.
- `[PDF_FOOTER]` moves the next Markdown block into the footer aligned to the bottom of the last PDF page.
- `[PDF_ALIGN_TOP]` keeps normal top-aligned content.
- `[PDF_ALIGN_CENTER]` vertically centers content when the document fits on one page; multi-page documents stay top-aligned.

Trailing empty source lines are ignored for footer placement. Mermaid export reuses an already rendered SVG when available and removes stale preview error messages before printing.

## Fenced code blocks and language aliases

RustPad recognizes common language names and aliases, including:

- JavaScript: `js`, `javascript`, `jsx`
- TypeScript: `ts`, `typescript`, `tsx`
- Python: `py`, `python`
- PHP: `php`
- Rust: `rs`, `rust`
- Shell: `sh`, `shell`, `bash`, `zsh`
- C and C++: `c`, `h`, `cpp`, `c++`, `cxx`, `hpp`
- C#: `cs`, `c#`, `csharp`
- Java, Kotlin, Go, Swift, Dart, Scala
- HTML, XML, SVG, CSS, SCSS, Sass, Less
- JSON, YAML, TOML, INI, SQL, GraphQL
- Markdown, Dockerfile, Makefile, PowerShell
- Lua, Perl, R, MATLAB, Nginx, Apache, Diff, and plain text

Standard code block:

````markdown
```python
print("Hello")
```
````

Code block with line numbers starting from line 1:

````markdown
```python=
print("Hello")
```
````

Code block with line numbers starting from a custom value:

````markdown
```python=101
print("Hello")
```
````

The `=number` suffix is a RustPad extension and may not be supported by other Markdown renderers.

Indent the opening and closing backtick fences and their content to move the entire displayed code block right by the same number of columns; RustPad strips the common indentation from the code itself.

## Infrastructure topology diagrams (`infra`)

Use **More > Infrastructure diagram** to insert a template in a Markdown note. The complete reference is in [docs/infrastructure.md](docs/infrastructure.md) ([Polish documentation](docs/infrastructure.pl.md)), including syntax, group types, link operators, styles, selectors, filters, failure analysis, layout, zoom persistence, printing and limits. It is maintained with the project sources and is **not displayed in a modal or copied into a note**.

Set `zoom: 90` inside an `infra` block to make 90% the default for all viewers. Changing the zoom controls in an editable note updates this directive and is saved with the document; on public/read-only pages it changes only the current viewer's display. Use `engine: dagre` with `density: tight` for tighter layouts, or keep the default `engine: elk` without the Spacing control. `node-size: compact` shortens labels with either engine. A full reference architecture is in [examples/infrastructure-full.md](examples/infrastructure-full.md).

## Heading links and member mentions

In Markdown preview, each heading includes a `#` link. Use regular Markdown links to jump to the section, for example:

```markdown
- [Run the upgrade](#run-the-upgrade)

## Run the upgrade
Step-by-step instructions here.
```

Heading IDs are created from the heading text (for example, `## Run the upgrade` becomes `#run-the-upgrade`). Repeated headings receive `-2`, `-3`, etc. You can also specify a stable ID with `## Instructions {#upgrade-steps}` and link to it using `[Instructions](#upgrade-steps)`. Opening a heading link scrolls the preview to that heading or the editor to its source line when in edit view. The existing `[TOC]` also links to these anchors.

A typed `@nickname` is shown with a colored badge only when the nickname belongs to an active registered owner or user with an accepted direct share of this pad or workspace. The list is retrieved only for logged-in owners and directly shared accounts; guests and users without a direct grant do not receive a member directory. In the Markdown source editor, typing `@` or a partial nickname such as `@do` opens an autocomplete menu of these authorized members. Use Up/Down to choose, Enter or Tab to insert the complete `@nickname`, Esc to dismiss, or click/tap a name. The list is refreshed after login or a resource reload and is never shown to guests. Mentions are visual only and do not send notifications.

The **Mentioned** row below the author/participant badges lists the recognized users currently mentioned in the note, with counts. Click `@nickname` to jump to the first mention, then click it again to cycle through the next occurrences (returning to the start). The editor selects the mention, the preview highlights it, and collapsed Markdown details sections open for a matching mention. Mentions in fenced/inline code, Markdown links, URLs, and emails are ignored. Only members returned by the resource access API are shown; the row disappears when none are mentioned or access is lost.

## Data

- SQLite database: `data/db/rustpad.db`
- Attachments: `data/files/pads/<id>_<token>/` and `data/files/notes/<id>_<token>/`
- Public attachment URL: `/f/<token>/<filename>`

In Docker, both directories are located under `/data`.

## Publishing a note as a page

Use the **Page** button in the editor. RustPad creates a permanent public `/s/<token>` URL, copies it to the clipboard, and opens it in a new tab. The page displays the current note and renders Markdown, images, video players, YouTube embeds, links, and Mermaid diagrams. Its header can toggle source line numbers and expand the document to the full browser width.

Publishing a protected note requires its password, but the generated public page itself is accessible without that password.

## Upload limit

Configure the maximum size of a single uploaded file for signed-in users with `UPLOAD_MAX_SIZE_MB` in `.env`, for example:

```env
UPLOAD_MAX_SIZE_MB=50
```

The default limit is 20 MB. Uploads by guests are disabled by default. Enable them deliberately and set their separate per-file limit with:

```env
GUEST_UPLOAD_ENABLED=true
GUEST_UPLOAD_MAX_SIZE_MB=5
```

Guest uploads still require read-write access to the note or workspace. Restart the project with `./dev.sh` after changing these values.

### Attachment space

| Variable | Default | Meaning |
| --- | --- | --- |
| `ACCOUNT_STORAGE_LIMIT_MB` | `1024` | Space for the attachments of one account |
| `UNOWNED_STORAGE_LIMIT_MB` | `1024` | Space shared by all notes and workspaces created without an account |
| `GUEST_UPLOAD_LIMIT_MB_PER_DAY` | `100` | How much one address may upload in 24 hours as a guest, or to a note without an owner |

`0` switches a limit off. An invalid value stops RustPad at startup with a message naming the variable.

- A file counts towards the owner of the note or workspace, no matter who uploaded it. Files of archived notes count until the note is deleted permanently.
- Handing a note over or moving it to somebody else's workspace requires enough space there. Otherwise nothing changes. Moving notes between one's own workspaces is always possible.
- The daily limit is kept in memory, so addresses are not stored with the files. It starts anew after a restart.

## Database selection

RustPad selects the database engine through `DATABASE_URL`:

- SQLite: `sqlite:///data/db/rustpad.db?mode=rwc&journal_mode=WAL&busy_timeout=5000`
- PostgreSQL: `postgres://rustpad:rustpad@postgres:5432/rustpad`
- MySQL: `mysql://rustpad:rustpad@mysql:3306/rustpad`

SQLite remains the default for development and small installations. WAL mode allows reads during writes, but SQLite still performs only one write at a time. `busy_timeout=5000` waits briefly instead of immediately returning a `database is locked` error. PostgreSQL or MySQL is recommended for many concurrent editors or multiple application instances.

Optional databases in Docker Compose: set `DATABASE_URL` in `.env`, where both addresses are prepared as comments. A value given only in the shell does not reach the container. Then start the matching profile:

```bash
# PostgreSQL
docker compose --profile pgsql up -d --build

# MySQL
docker compose --profile mysql up -d --build
```

During the first start the application may restart a few times until the database is ready. Changing `DATABASE_URL` does not move existing data to the other database.

Migrations are stored in `migrations/sqlite`, `migrations/postgres`, and `migrations/mysql`. Runtime SQL statements are centralized in `src/queries.rs`, while `src/database.rs` selects the driver and configures the connection.

## Optional user accounts and password reset

Nicknames can be used anonymously while they remain unregistered. Registering a nickname reserves it and requires a valid login session before it can be used in editor WebSocket connections.

Configure `PUBLIC_URL`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_SECURITY`, `SMTP_USERNAME`, `SMTP_PASSWORD`, and `SMTP_FROM` to enable password-reset emails. `SMTP_FROM` accepts both `RustPad <no-reply@example.com>` and a value wrapped in one matching pair of single or double quotes, as may be passed literally by container env-file implementations. `SMTP_SECURITY` accepts `none` (plain SMTP, typically an internal relay on port 25), `starttls`, or `tls` (implicit TLS, commonly port 465). When omitted, it defaults to `tls` for port 465, `starttls` for port 587, and `starttls` for every other port, including 25. Without encryption, reset links and the SMTP password travel in plain text, so a server without TLS has to be allowed explicitly with `SMTP_SECURITY=none`; RustPad then logs a warning at startup. SMTP authentication is enabled only when both `SMTP_USERNAME` and `SMTP_PASSWORD` are non-empty. Reset links expire after 30 minutes and can be used only once.

## Browser libraries

`static/libs/rustpad-player` is project-owned and stays in the repository. Mermaid and Highlight.js are generated locally and ignored by Git. Refresh or restore them with:

```bash
python3 scripts/update_browser_libs.py
```

The standard-library-only updater checks the current stable npm releases, verifies tarball integrity, and stores each license beside the generated files. `./dev.sh` runs it before local Cargo development. Docker performs the same download in the `browser-libs` stage; `dev.sh` sets `BROWSER_LIBS_REFRESH` so Docker does not reuse a stale dependency layer.

The editor serves all browser libraries through `/assets` and never loads Mermaid or Highlight.js directly from a public CDN.

## Diagnostics and logging

Server logs use `tracing`. Configure verbosity with `RUST_LOG`, for example:

```env
RUST_LOG=rustpad=debug,tower_http=info
```

Important lifecycle, database, authentication, password-reset, and WebSocket events are logged. Passwords, session tokens, reset tokens, SMTP credentials, and authorization headers are never logged.

Browser diagnostics are configured separately with `FRONTEND_LOG_LEVEL`. Supported values are `off`, `error`, `warn`, `info`, and `debug`; the default is `warn`. URL parameters cannot enable diagnostics. Use `debug` only in trusted development environments. Production should normally use `warn` or `error`.

## Registration and SMTP

Set `REGISTRATION_ENABLED=true` to enable registration. After an account is created, the application sends an SMTP message containing the nickname and `PUBLIC_URL`.

Set `ACCOUNT_CONFIRMATION_REQUIRED=true` to require users to click a confirmation link before signing in. This option is disabled by default and requires SMTP configuration.

**Upgrading to 0.2.109:** an installation with `SMTP_PORT` other than 465 or 587 and no `SMTP_SECURITY` used to send mail unencrypted. It now requires STARTTLS. If the mail server does not support it, set `SMTP_SECURITY=none`. Installations that set `SMTP_SECURITY` are not affected.

For a local mail server on port 25 without encryption set:

```env
SMTP_PORT=25
SMTP_SECURITY=none
```

`SMTP_USERNAME` and `SMTP_PASSWORD` also work with `none`; leave them empty when the server does not offer authentication. With `starttls` and `tls` the server certificate must be trusted and match `SMTP_HOST`; a self-signed certificate is rejected.

A wrong mail setting does not stop RustPad at startup, and the password reset form does not report a delivery error. Look for `SMTP delivery failed` in the log:

```bash
docker compose logs app | grep -i smtp
```

## Running behind a reverse proxy

Limits on logins, passwords and new notes are counted per client address. RustPad takes the address from the connection. When the connection comes from a trusted proxy, it uses the address reported by that proxy instead.

| Variable | Default | Meaning |
| --- | --- | --- |
| `TRUSTED_PROXIES` | `private` | Who may report client addresses: `private` (loopback and private networks), `none`, or a comma-separated list of addresses and networks, e.g. `172.18.0.0/16,10.0.0.5` |
| `CLIENT_IP_HEADER` | `auto` | `auto` (`X-Forwarded-For`, then `X-Real-IP`), `x-forwarded-for`, `x-real-ip`, or `cf-connecting-ip` |

- The proxy must set `X-Forwarded-For`, otherwise all visitors share one address and their limits. RustPad logs a warning in that case and applies higher limits to the shared address. In nginx use `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`, in HAProxy `option forwardfor`, see [HAProxy](#haproxy). Caddy and Traefik set it themselves.
- A proxy with a public address must be listed in `TRUSTED_PROXIES`.
- With the default, a device in the same private network that reaches RustPad directly can report any address. To prevent it, list only your proxy.
- Use `cf-connecting-ip` only when all traffic comes through Cloudflare. List Cloudflare's networks, or your local tunnel or proxy, in `TRUSTED_PROXIES`.
- `X-Forwarded-Proto: https` from a trusted proxy switches HSTS on for 180 days, without subdomains.

### HAProxy

With HAProxy on the same host, publish RustPad only locally and let HAProxy connect to `127.0.0.1:8200`:

```env
RUSTPAD_PORT=127.0.0.1:8200
```

Without Docker set `APP_HOST=127.0.0.1` instead.

```haproxy
backend rustpad_app
    mode http
    http-request del-header X-Forwarded-For
    http-request del-header X-Real-IP
    option forwardfor
    http-request set-header X-Forwarded-Proto https
    timeout tunnel 1h
    server rustpad-app 127.0.0.1:8200 check
```

- The `del-header` lines remove addresses sent by the client. Without them a device in a private network can get around the limits. Leave them out when another proxy, such as Cloudflare, stands in front of HAProxy.
- `timeout tunnel` keeps live editing connections open.
- The default `TRUSTED_PROXIES=private` is enough. In Docker, RustPad sees HAProxy under the gateway address of the container network, so `TRUSTED_PROXIES=127.0.0.1` does not work there.

A complete example with a separate file domain is in `docker/example_hahproxy_files.conf`. Check the configuration with `haproxy -c -f /etc/haproxy/haproxy.cfg` before reloading.

To see whether client addresses arrive, open the site and search the log. No result is correct; a health check from HAProxy can cause the `carry no client address` message.

```bash
docker compose logs app | grep security::proxy
```

## Limits

| Variable | Default | Meaning |
| --- | --- | --- |
| `CREATE_LIMIT_PER_HOUR` | `120` | New notes and workspaces per account, or per address for guests |
| `REGISTRATION_LIMIT_PER_HOUR` | `30` | Registrations and lookups of taken nicknames per address; `0` switches the limit off |
| `MAIL_LIMIT_PER_HOUR` | `100` | Invitations and note transfers per account |
| `WEBSOCKET_MAX_CONNECTIONS` | `5000` | Open live connections in total |
| `WEBSOCKET_MAX_CONNECTIONS_PER_CLIENT` | `200` | Open live connections per address |
| `HISTORY_MERGE_SECONDS` | `10` | Merge quick successive saves by one person into one version; `0` keeps every save |
| `HISTORY_RETENTION_DAYS` | `0` | Delete versions older than this, always keeping the newest one; `0` keeps all |
| `NOTE_TRANSFER_TTL_DAYS` | `14` | How long a handed-over note waits for an answer |
| `USER_SESSION_MAX_DAYS` | `30` | Sessions are not extended beyond this age |
| `LIMIT_EXEMPT_ADDRESSES` | empty | Addresses and networks without limits per address, see below |

### Addresses without limits

Everybody in a company that uses one public address shares the limits of that address. After 30 wrong logins in 15 minutes, nobody there can log in for a while. List such addresses, separated by commas, and restart RustPad:

```dotenv
LIMIT_EXEMPT_ADDRESSES=203.0.113.10,198.51.100.0/24,2001:db8:5::/48
```

In `rustpad.yaml` the setting is `limit_exempt_addresses`. An invalid entry stops the startup with a message. The log lists the exempt addresses at every startup.

| Switched off for these addresses | Still applies |
| --- | --- |
| 30 wrong logins per address in 15 minutes | 5 wrong logins to one account from one address, and 60 from all addresses, in 15 minutes |
| 50 wrong passwords of notes and workspaces per address in 15 minutes | wrong passwords of one note or workspace: 100 in 15 minutes instead of 10 |
| Registrations, password resets and repeated confirmations per address | 3 password resets per address and mailbox in an hour, e-mails per recipient and per account |
| Notes, workspaces and daily uploads of guests | size of one file and [attachment space](#attachment-space) |
| Live connections per address | `WEBSOCKET_MAX_CONNECTIONS` for the whole server |

- List the addresses of the users, as RustPad sees them behind the proxy, and never the address of the proxy. Requests from a proxy that does not report the client are not exempt.
- Somebody at an exempt address can try passwords of many accounts, so list only networks you trust and keep them small. RustPad warns about very large networks and about addresses of trusted proxies.
- The reverse proxy must replace `X-Forwarded-For` sent by clients, as in the [HAProxy](#haproxy) example. Otherwise, with the default `TRUSTED_PROXIES`, a device in a private network can pretend to have an exempt address.

## Attachment storage

RustPad supports two interchangeable attachment backends selected in `.env`:

- `STORAGE_DRIVER=local` stores files under `FILES_DIR` and is the default.
- `STORAGE_DRIVER=s3` uses an S3-compatible service such as AWS S3, Garage, Ceph RGW, OpenStack, or MinIO.

| Variable | Default | Meaning |
| --- | --- | --- |
| `S3_ENDPOINT` | AWS | Address of the service, for example `http://garage:3900` |
| `S3_REGION` | `us-east-1` | Region; `garage` for the Docker Garage service |
| `S3_BUCKET` | required | Bucket for the attachments |
| `S3_ACCESS_KEY`, `S3_SECRET_KEY` | required | Credentials |
| `S3_FORCE_PATH_STYLE` | `false` | `true` for Garage and most self-hosted services |

Stored attachment paths remain `/f/{token}/{filename}` for both backends. RustPad validates access and streams objects through the API, so the bucket does not need to be public and existing database records do not require migration.

RustPad automatically selects one of two file-serving modes:

- **Single domain** (default): leave `FILES_PUBLIC_URL` unset. `/f/{token}/{filename}` is served on `APP_PORT` (default 3000), with application-relative attachment links. `FILES_PORT` is ignored and no second listener starts.
- **Dedicated file domain**: set `FILES_PUBLIC_URL=files.note.example.com`. RustPad generates attachment links on that origin and starts a separate attachment-only router on `FILES_PORT` (default 3001, same `APP_HOST`). The application router on `APP_PORT` no longer serves `/f/...`. The file router serves `GET`/`HEAD /f/{token}/{filename}` and the health checks `GET`/`HEAD /health` (both return HTTP 200 and `ok` for GET); all other paths return an empty 404 response. The original link-based file access, local/S3 storage, and stored database paths remain unchanged.

Bare domains are normalized to HTTPS; `http://` is allowed for local testing. For a dedicated origin, point its reverse proxy directly at `APP_HOST:FILES_PORT` (e.g. `rustpad:3001` from another container in the same network). There is no need for proxy path deny-lists. For monitoring, request `http://rustpad:3001/health` from inside the network. The application origin continues to point at `APP_HOST:APP_PORT`.

**Upgrading an existing file-subdomain deployment:** change the subdomain's proxy upstream from port 3000 to port 3001 before/when installing this release. Existing attachment URLs and database records do not change. Without the proxy change, old attachment requests will return 404 at the application port. `FILES_PORT` must be between 1 and 65535 and differ from `APP_PORT` when the separate domain is enabled. Both listeners must be reachable from their respective proxies.

With Docker Compose, containers on the same network can proxy directly to `app:3001` without additional published ports. If your reverse proxy runs on the host/outside the Compose network, publish the file listener explicitly:

```sh
docker compose -f docker-compose.yml -f docker-compose.files.yml up -d --build
```

This optional override maps `${RUSTPAD_FILES_PORT:-3001}` on the Docker host to `${FILES_PORT:-3001}` in the container. Do not use it if you do not need a host-published attachment port. Example reverse-proxy configurations are in `docker/example_files_vhost.conf` and `docker/example_hahproxy_files.conf`.

Set `ASSET_CACHE_MAX_AGE_SECONDS=0` or `FILE_CACHE_MAX_AGE_SECONDS=0` to disable browser caching. RustPad then sends `Cache-Control: no-cache, no-store, must-revalidate`; positive values use `public, max-age=<seconds>`.

### Garage

For the optional Docker Garage service, configure the S3 variables shown in `.env.example` and generate your own values:

```sh
echo "S3_ACCESS_KEY=GK$(openssl rand -hex 16)"
echo "S3_SECRET_KEY=$(openssl rand -hex 32)"
echo "GARAGE_RPC_SECRET=$(openssl rand -hex 32)"
```

Garage does not start when one of them is missing; `docker compose logs garage` names the problem. Then run:

```sh
docker compose --profile s3 up -d --build
```

**Upgrading to 0.2.109 with existing files:** attachments and the bucket stay in `data/garage`, nothing has to be copied.

1. Before starting the new version add `GARAGE_RPC_SECRET` to `.env`. If `S3_ACCESS_KEY` and `S3_SECRET_KEY` are not there, add them too; otherwise leave them unchanged for now. Everything then works as before.
2. If you used the example keys from an older `.env.example`, replace them, because they are public. Note the old access key, put new values in `.env` and run `docker compose --profile s3 up -d`. Garage creates the new key and gives it access to the bucket.
3. Check that an attachment opens, then remove the old key: `docker compose exec garage /garage key delete --yes <old access key>`.

Ports 3900 and 3903 are now published only on `127.0.0.1`. If another host needs them, set `GARAGE_BIND_ADDRESS`.

Garage runs as a separate Compose service. Existing PostgreSQL and MySQL profiles remain unchanged. The included single-node setup is intended for local or self-hosted development without redundancy. Production Garage deployments should use a properly designed multi-node configuration.

## Authentication: local, LDAP, LDAPS, or Active Directory

Choose exactly one authentication backend:

```env
AUTHORIZATION_TYPE=local
```

Supported values:

- `local` - built-in registration and password login
- `ldap` - OpenLDAP-compatible directory
- `ad` - Microsoft Active Directory defaults

For `ldap` and `ad`, RustPad searches the directory with the service account, validates the password by binding as the user, and automatically provisions a local account. Existing sessions, ownership, sharing, and other account functions continue to use the existing `users` table. Local registration and guest nickname access are disabled. Visitors without an account can read unprotected notes and public pages, but can create or change content only through a share link that allows editing.

The nickname is generated as `LDAP_ORGANIZATION/displayName`, for example `example/Mateusz Testowy`. Directory accounts are stored using a stable `entryUUID` (LDAP) or `objectGUID` (AD), while e-mail, nickname, and DN are synchronized after every successful login.

### OpenLDAP

```env
AUTHORIZATION_TYPE=ldap
LDAP_URL=ldap://10.87.2.6:389
LDAP_STARTTLS=false
LDAP_BIND_DN=cn=admin,dc=example,dc=org
LDAP_BIND_PASSWORD=admin
LDAP_BASE_DN=ou=people,dc=example,dc=org
LDAP_ORGANIZATION=example
```

`ldap://` with `LDAP_STARTTLS=false` works without TLS and needs no other settings; `LDAP_TLS_VERIFY` has no effect then. The passwords of users and of the service account travel in plain text, so use it only when the directory runs on the same host or in a trusted network. Otherwise choose `LDAP_STARTTLS=true` or `ldaps://`.

In `ldap` mode the defaults are:

```env
LDAP_USER_FILTER=(uid={username})
LDAP_USERNAME_ATTRIBUTE=uid
LDAP_EMAIL_ATTRIBUTE=mail
LDAP_DISPLAY_NAME_ATTRIBUTE=displayName
```

### Active Directory

```env
AUTHORIZATION_TYPE=ad
LDAP_URL=ldaps://ad.example.org:636
LDAP_STARTTLS=false
LDAP_BASE_DN=DC=example,DC=org
LDAP_BIND_DN=CN=rustpad-bind,OU=Service Accounts,DC=example,DC=org
LDAP_BIND_PASSWORD=secret
LDAP_ORGANIZATION=example
```

In `ad` mode the defaults are:

```env
LDAP_USER_FILTER=(|(sAMAccountName={username})(userPrincipalName={username}))
LDAP_USERNAME_ATTRIBUTE=sAMAccountName
LDAP_EMAIL_ATTRIBUTE=mail
LDAP_DISPLAY_NAME_ATTRIBUTE=displayName
```

All LDAP attributes and filters can still be overridden explicitly. By default TLS certificates are verified. For a trusted internal or test server using a self-signed certificate, `LDAP_TLS_VERIFY=false` keeps LDAPS/StartTLS encryption enabled without requiring a custom CA file. Do not disable verification on untrusted networks.

Additional directory options:

```env
LDAP_EXTERNAL_ID_ATTRIBUTE=entryUUID
LDAP_EMAIL_REQUIRED=true
LDAP_LINK_EXISTING_BY_EMAIL=false
LDAP_TLS_VERIFY=true
LDAP_CONNECT_TIMEOUT_SECONDS=5
LDAP_OPERATION_TIMEOUT_SECONDS=10
```

For Active Directory, the default external identifier is `objectGUID`. Set `LDAP_LINK_EXISTING_BY_EMAIL=true` only during an intentional migration of existing local or legacy LDAP accounts; otherwise an e-mail collision is rejected. Linking ends the earlier sessions of the account and its local password. An account that was never confirmed keeps its notes, but they become private and lose their sharing and passwords.

Passwords of directory accounts are managed only by the directory, also after switching back to `AUTHORIZATION_TYPE=local`. To turn such an account into a local one, so that its owner can set a password with "Forgot password?", change it in the database:

```sql
UPDATE users SET auth_provider = 'local', external_id = NULL WHERE email_key = 'user@example.com';
```

### Test LDAP

```bash
cd docker/ldap
docker compose up -d
```

Test users:

- `admin` / `test1234`
- `user` / `test1234`

LDAP: `ldap://<host>:12389`, base DN `ou=people,dc=organization,dc=local`

phpLDAPadmin: `http://<host>:12390`

Administrator: `cn=admin,dc=organization,dc=local` / `admin`

These passwords are public and both ports are open on all addresses of the host. Use this directory only for tests.

## CLI and YAML configuration

RustPad reads `.env` as before and can additionally load a YAML file. Environment variables have higher priority than YAML values.

```bash
rustpad --version
rustpad --help
rustpad --config /etc/rustpad/rustpad.yaml check-config
rustpad --config /etc/rustpad/rustpad.yaml migrate
rustpad --config /etc/rustpad/rustpad.yaml
```

`check-config` validates YAML syntax, supported keys, value types, required LDAP/S3/SMTP fields, database URL scheme, paths and dependent settings. It does not connect to the database or LDAP server. Example deployment files are in `systemd/`.

### Database query layout

SQL is selected explicitly by database engine. Application code uses logical query identifiers from `src/queries/mod.rs`; complete engine-specific statements live in:

- `src/queries/sqlite.rs`
- `src/queries/postgres.rs`
- `src/queries/mysql.rs`

PostgreSQL statements use native `$1`, `$2`, ... placeholders. Query text is not rewritten at runtime, and result-shape casts are defined independently for each engine.

## Random API test data

`tests/random_data.py` creates data only through RustPad's HTTP API. It logs in, obtains a CSRF token, creates workspaces and notes, and can seed the initial Markdown content from generated text or cached snapshots of random Wikipedia pages with Wikimedia images.

```bash
export RUSTPAD_TEST_PASSWORD='test1234'
python3 tests/random_data.py \
  --ip localhost \
  --port 3000 \
  --source wikipedia \
  --notes 10000 \
  --workspaces 10 \
  --notes-in-workspaces 1000 \
  --user test
```

`--notes-in-workspaces` is applied to every workspace. The example creates 10,000 standalone notes and another 10,000 notes inside 10 workspaces. Wikipedia mode never falls back to generated content. Use `--wikipedia-images`, `--wikipedia-attempts`, `--workers`, `--source-pool-size`, `--scheme https`, `--base-url`, or `--dry-run` as needed. The login value may be a local account e-mail or an LDAP/AD username.

### HTTP response compression

Rustpad optionally supports Brotli and gzip for HTTP responses. Add to `.env` (or the YAML config):

```dotenv
HTTP_COMPRESSION=true
```

Defaults to `false`. When enabled, the server selects Brotli or gzip supported by the browser via `Accept-Encoding`, and sends ordinary responses otherwise. This does **not** compress live WebSocket messages. When a reverse proxy already applies HTTP compression, avoid double configuration where possible.

### Infrastructure explorer (0.2.101)

Infrastructure diagrams (`infra` fences) support five integrated interactions:

- **Connections:** click a group to focus on its direct links and open a host/relationship panel.
- **A → B path:** choose the starting group and then the destination; highlights the shortest *directed* path (in number of hops), respecting the active relationship filter. Clicking a third group starts a new path.
- **Failure impact:** choose a group to highlight upstream groups depending on the selected group (reverse traversing declared arrows). By default, only traffic, replication and storage relationships are considered. This is a hypothetical topology analysis, **not** live health checks, guaranteed outage prediction, or high-availability analysis.
- **Relationship filters:** `traffic`, `monitoring`, `logging`, `backup`, `replication`, `storage`, `security`, `management`, `other`. For deterministic classification add e.g. `APP -> Prometheus: metrics [type=monitoring]`; otherwise an inferred category is used. Filtering does not edit the note.
- **Zoom and minimap:** +/- in 25% steps (50–300%), 100% reset, click minimap to navigate large diagrams; print/PDF hides exploratory UI and shows the normal schematic.

The sidebar shows expanded hostnames and existing declared group relationships, not IPs/ports that were not supplied. All interaction is client-side, with no infrastructure discovery or network polling. The direction, responsive fit/scroll options, and expanded-host PDF printing remain available. The editor's infrastructure help (`?`, next to **More → Infrastructure diagram**) opens the complete manual, including operators, host patterns, styles, modes, layout, printing and limits; the rendered diagram does not display help controls.

Tests: `node scripts/test_infrastructure_explorer.mjs` and `python scripts/test_infrastructure_explorer_browser.py` (Chromium/Playwright), alongside existing infrastructure tests.
