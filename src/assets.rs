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
    "emoji-data",
    "emoji-groups",
    "emoji-picker",
    "emoji-shortcodes",
    "image-alias",
    "image-upload",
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
    "security",
    "select",
];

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
    let html = template
        .replace("__APP_THEME_BOOTSTRAP__", &format!("{}{}", theme_bootstrap(), language_bootstrap()))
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

    let mut response = Html(html).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-cache, no-store"),
    );
    response
}

pub fn theme_bootstrap() -> &'static str {
    r#"<script>(()=>{const key="rustpad:theme",guestKey="rustpad:guest-theme",authKey="rustpad:auth-state";let theme=matchMedia("(prefers-color-scheme: light)").matches?"light":"dark";try{const signedIn=localStorage.getItem(authKey)==="1";const saved=signedIn?localStorage.getItem(key):(localStorage.getItem(guestKey)||localStorage.getItem(key));if(saved==="light"||saved==="dark")theme=saved}catch{}const root=document.documentElement;root.dataset.theme=theme;root.style.colorScheme=theme;const meta=document.querySelector('meta[name="color-scheme"]');if(meta)meta.content=theme})();</script>"#
}

pub fn language_bootstrap() -> &'static str {
    r#"<script>(()=>{const key="rustpad:language",guestKey="rustpad:guest-language",authKey="rustpad:auth-state";let lang="en";try{const signedIn=localStorage.getItem(authKey)==="1";const saved=signedIn?localStorage.getItem(key):(localStorage.getItem(guestKey)||localStorage.getItem(key));if(saved)lang=saved}catch{}const root=document.documentElement;root.lang=lang;if(lang!=="en"){root.dataset.i18nPending="true";root.style.visibility="hidden"}})();</script>"#
}

pub fn stylesheet_tag(asset_version: &str, name: &str) -> String {
    AssetUrls::new(asset_version).stylesheet(name)
}

pub fn import_map_tag(asset_version: &str) -> String {
    AssetUrls::new(asset_version).import_map()
}

pub fn i18n_entrypoint() -> &'static str {
    r#"<script type="module">import { initI18n } from "@rustpad/i18n";await initI18n();</script>"#
}

fn frontend_config(
    frontend_log_level: &str,
    upload_max_size_bytes: usize,
    external_auth: bool,
    asset_version: &str,
) -> String {
    format!(
        r#"<script>window.__RUSTPAD_CONFIG__=Object.freeze({{frontendLogLevel:"{}",uploadMaxSizeBytes:{},externalAuth:{},assetVersion:"{}"}});</script>"#,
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
        format!(r#"<link rel="stylesheet" href="{}">"#, self.url(path))
    }

    fn entrypoint(&self, name: &str) -> String {
        let entrypoint = self.url(&format!("js/{name}.js"));
        format!(
            r#"<script type="module">import {{ initI18n }} from "@rustpad/i18n";import {{ initHeaderPreferences }} from "@rustpad/preferences";import {{ initSelectControls }} from "@rustpad/select";await initI18n();initHeaderPreferences();await import("{}");initSelectControls();</script>"#,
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

        format!(r#"<script type="importmap">{{"imports":{{{imports}}}}}</script>"#)
    }
}

fn escape_js_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('<', "\\u003c")
}
