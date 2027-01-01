/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use axum::{
    http::{HeaderValue, header},
    response::{Html, IntoResponse, Response},
};

const MODULES: &[&str] = &[
    "api",
    "authorship",
    "auth-ui",
    "clipboard",
    "collaboration",
    "collaboration-session",
    "connection-state",
    "dom-reconcile",
    "editor-format",
    "editor-wrap",
    "emoji-data",
    "emoji-groups",
    "emoji-picker",
    "emoji-shortcodes",
    "image-alias",
    "image-upload",
    "infrastructure",
    "i18n",
    "logger",
    "line-links",
    "markdown",
    "mention-autocomplete",
    "mention-navigation",
    "modal",
    "note-api",
    "note-editor",
    "note-files",
    "preview-edit",
    "preferences",
    "pdf-export",
    "render-queue",
    "session",
    "socket",
    "toast",
    "theme",
    "url-state",
    "vendor-libs",
    "virtual-editor-layers",
    "security",
    "select",
];

/// Marks the application's own scripts; replaced in every response.
const CSP_NONCE: &str = "__CSP_NONCE__";

pub fn render_html(
    template: &str,
    asset_version: &str,
    registration_enabled: bool,
    external_auth: bool,
    frontend_log_level: &str,
    upload_max_size_bytes: usize,
    entrypoint: &str,
) -> Response {
    let urls = AssetUrls::new(asset_version);
    let frontend_config = frontend_config(
        frontend_log_level,
        upload_max_size_bytes,
        external_auth,
        asset_version,
    );
    let app_stylesheets = format!(
        "{}{}",
        urls.stylesheet("styles"),
        urls.stylesheet_path("libs/rustpad-player/player.css"),
    );
    let show_note_loader = matches!(entrypoint, "pad" | "note");
    let html = template
        .replace(
            "__APP_THEME_BOOTSTRAP__",
            &format!(
                "{}{}{}",
                theme_bootstrap(),
                language_bootstrap(),
                if show_note_loader { loading_bootstrap() } else { String::new() }
            ),
        )
        .replace("__APP_LOADING_OVERLAY__", if show_note_loader { loading_overlay() } else { "" })
        .replace("__APP_STYLESHEET__", &app_stylesheets)
        .replace("__APP_IMPORT_MAP__", &urls.import_map())
        .replace("__APP_ENTRYPOINT__", &urls.entrypoint(entrypoint))
        .replace(
            "__REGISTRATION_ENABLED__",
            if registration_enabled {
                "true"
            } else {
                "false"
            },
        )
        .replace(
            "</head>",
            &format!(
                r#"<link rel="icon" href="/favicon.svg" type="image/svg+xml"><link rel="icon" href="/favicon.ico" sizes="any"><link rel="icon" href="/favicon-32.png" type="image/png" sizes="32x32"><link rel="apple-touch-icon" href="/apple-touch-icon.png">{frontend_config}</head>"#
            ),
        );

    let mut response = html_response(html);
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache, no-store"),
    );
    response
}

/// Sends a page with a fresh nonce, so only the scripts the application itself put
/// on the page can run.
pub fn html_response(html: String) -> Response {
    let nonce = crate::db::random_suffix(32);
    let mut response = Html(html.replace(CSP_NONCE, &nonce)).into_response();
    response.headers_mut().insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_str(&content_security_policy(&nonce)).expect("the nonce is alphanumeric"),
    );
    response
}

fn content_security_policy(nonce: &str) -> String {
    // Notes may embed pictures, sound and video from any address, and both the
    // previews and the diagrams set inline styles.
    format!(
        "default-src 'self'; \
         script-src 'self' 'nonce-{nonce}'; \
         script-src-attr 'none'; \
         style-src 'self' 'unsafe-inline'; \
         img-src 'self' data: blob: http: https:; \
         media-src 'self' data: blob: http: https:; \
         font-src 'self' data:; \
         connect-src 'self'; \
         frame-src https://www.youtube-nocookie.com; \
         object-src 'none'; \
         base-uri 'self'; \
         form-action 'self'; \
         frame-ancestors 'none'"
    )
}

fn loading_bootstrap() -> String {
    // Embedded critical CSS and controller are available before the external assets.
    format!(
        "<style>{}</style><script nonce=\"__CSP_NONCE__\">{}</script>",
        include_str!("../static/css/boot-loading.css"),
        include_str!("../static/js/boot-loading.js"),
    )
}

fn loading_overlay() -> &'static str {
    r#"<div id="app-boot-overlay" role="status" aria-live="polite" aria-label="Loading RustPad">
        <div class="app-boot-card">
            <div class="app-boot-brand" aria-label="RustPad" role="img">
                <span class="app-boot-wordmark" aria-hidden="true">RustPad</span>
            </div>
            <h2 id="app-boot-heading">Loading…</h2>
            <p id="app-boot-stage">Preparing the interface</p>
            <div id="app-boot-progress" class="app-boot-track" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0" aria-label="Startup progress">
                <div id="app-boot-progress-fill"></div>
            </div>
            <p id="app-boot-count">0 of 5 stages completed</p>
            <ol class="app-boot-steps" aria-label="Loading stages">
                <li id="app-boot-step-assets"><span>Interface</span></li>
                <li id="app-boot-step-language"><span>Language</span></li>
                <li id="app-boot-step-libraries"><span>Editor</span></li>
                <li id="app-boot-step-access"><span>Access</span></li>
                <li id="app-boot-step-files"><span>Note</span></li>
            </ol>
            <button type="button" id="app-boot-retry" hidden>Reload page</button>
        </div>
    </div>"#
}

pub fn theme_bootstrap() -> &'static str {
    r#"<script nonce="__CSP_NONCE__">(()=>{const key="rustpad:theme",guestKey="rustpad:guest-theme",authKey="rustpad:auth-state";let theme=matchMedia("(prefers-color-scheme: light)").matches?"light":"dark";try{const signedIn=localStorage.getItem(authKey)==="1";const saved=signedIn?localStorage.getItem(key):(localStorage.getItem(guestKey)||localStorage.getItem(key));if(saved==="light"||saved==="dark")theme=saved}catch{}const root=document.documentElement;root.dataset.theme=theme;root.style.colorScheme=theme;const meta=document.querySelector('meta[name="color-scheme"]');if(meta)meta.content=theme})();</script>"#
}

pub fn language_bootstrap() -> &'static str {
    r#"<script nonce="__CSP_NONCE__">(()=>{const key="rustpad:language",guestKey="rustpad:guest-language",authKey="rustpad:auth-state";let lang="en";try{const signedIn=localStorage.getItem(authKey)==="1";const saved=signedIn?localStorage.getItem(key):(localStorage.getItem(guestKey)||localStorage.getItem(key));if(saved)lang=saved}catch{}const root=document.documentElement;root.lang=lang;if(lang!=="en"){root.dataset.i18nPending="true";root.style.visibility="hidden"}})();</script>"#
}

pub fn stylesheet_tag(asset_version: &str, name: &str) -> String {
    AssetUrls::new(asset_version).stylesheet(name)
}

pub fn import_map_tag(asset_version: &str) -> String {
    AssetUrls::new(asset_version).import_map()
}

pub fn i18n_entrypoint() -> &'static str {
    r#"<script type="module" nonce="__CSP_NONCE__">import { initI18n } from "@rustpad/i18n";await initI18n();</script>"#
}

fn frontend_config(
    frontend_log_level: &str,
    upload_max_size_bytes: usize,
    external_auth: bool,
    asset_version: &str,
) -> String {
    format!(
        r#"<script nonce="__CSP_NONCE__">window.__RUSTPAD_CONFIG__=Object.freeze({{frontendLogLevel:"{}",uploadMaxSizeBytes:{},externalAuth:{},assetVersion:"{}"}});</script>"#,
        escape_js_string(frontend_log_level),
        upload_max_size_bytes,
        external_auth,
        escape_js_string(asset_version),
    )
}

struct AssetUrls<'a> {
    version: &'a str,
}

impl<'a> AssetUrls<'a> {
    fn new(version: &'a str) -> Self {
        Self { version }
    }

    fn url(&self, path: &str) -> String {
        format!("/assets/{path}?v={}", self.version)
    }

    fn stylesheet(&self, name: &str) -> String {
        self.stylesheet_path(&format!("css/{name}.css"))
    }

    fn stylesheet_path(&self, path: &str) -> String {
        format!(
            r#"<link rel="stylesheet" data-rustpad-shell-css href="{}">"#,
            self.url(path)
        )
    }

    fn entrypoint(&self, name: &str) -> String {
        let entrypoint = self.url(&format!("js/{name}.js"));
        format!(
            r#"<script type="module" nonce="__CSP_NONCE__">const boot=window.__RUSTPAD_LOADING__;try{{const [i18n,prefs,select]=await Promise.all([import("@rustpad/i18n"),import("@rustpad/preferences"),import("@rustpad/select")]);boot?.complete("js");await i18n.initI18n();boot?.complete("language");prefs.initHeaderPreferences();await import("{}");select.initSelectControls();boot?.complete("libraries");}}catch(error){{console.error("RustPad startup failed",error);boot?.fail(error);}}</script>"#,
            escape_js_string(&entrypoint)
        )
    }

    fn import_map(&self) -> String {
        let imports = MODULES
            .iter()
            .map(|module| {
                format!(
                    r#""@rustpad/{module}":"{}""#,
                    self.url(&format!("js/{module}.js"))
                )
            })
            .collect::<Vec<_>>()
            .join(",");

        format!(
            r#"<script type="importmap" nonce="__CSP_NONCE__">{{"imports":{{{imports}}}}}</script>"#
        )
    }
}

fn escape_js_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('<', "\\u003c")
}
