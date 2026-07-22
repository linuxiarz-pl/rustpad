export function passwordKey(workspaceSlug) { return `rustpad:workspace:${workspaceSlug}:password`; }
export function getPassword(workspaceSlug) { return sessionStorage.getItem(passwordKey(workspaceSlug)) || ""; }
export function setPassword(workspaceSlug, password) { if (password) sessionStorage.setItem(passwordKey(workspaceSlug), password); else sessionStorage.removeItem(passwordKey(workspaceSlug)); }
const NICKNAME_KEY = "rustpad:nickname";
const NICKNAME_COOKIE = "rustpad_nickname";
// A session cookie is shared by tabs, but disappears when the browser session
// ends. The nickname is not an authentication secret.
function getCookie(name) {
  const prefix = `${name}=`;
  const item = document.cookie.split("; ").find(value => value.startsWith(prefix));
  if (!item) return "";
  try { return decodeURIComponent(item.slice(prefix.length)); } catch { return ""; }
}
function setNicknameCookie(value) {
  if (value) document.cookie = `${NICKNAME_COOKIE}=${encodeURIComponent(value)}; Path=/; SameSite=Lax`;
  else document.cookie = `${NICKNAME_COOKIE}=; Path=/; SameSite=Lax; Max-Age=0`;
}
localStorage.removeItem(NICKNAME_KEY);
export function getNickname() {
  const nickname = sessionStorage.getItem(NICKNAME_KEY) || getCookie(NICKNAME_COOKIE);
  if (nickname) sessionStorage.setItem(NICKNAME_KEY, nickname);
  return nickname;
}
export function setNickname(value) {
  const nickname = value.trim();
  if (nickname) sessionStorage.setItem(NICKNAME_KEY, nickname);
  else sessionStorage.removeItem(NICKNAME_KEY);
  setNicknameCookie(nickname);
}

const AUTH_TOKEN_KEY = "rustpad:auth-token";
const legacyAuthToken = localStorage.getItem(AUTH_TOKEN_KEY);
if (legacyAuthToken && !sessionStorage.getItem(AUTH_TOKEN_KEY)) sessionStorage.setItem(AUTH_TOKEN_KEY, legacyAuthToken);
localStorage.removeItem(AUTH_TOKEN_KEY);
export function getAuthToken() { return sessionStorage.getItem(AUTH_TOKEN_KEY) || ""; }
export function setAuthSession(session) { sessionStorage.setItem(AUTH_TOKEN_KEY, session.token); setNickname(session.nickname); }
export function clearAuthSession() {
  localStorage.removeItem(AUTH_TOKEN_KEY);
  sessionStorage.removeItem(AUTH_TOKEN_KEY);
  localStorage.removeItem(NICKNAME_KEY);
  sessionStorage.removeItem(NICKNAME_KEY);
  setNicknameCookie("");
}
export async function resolveIdentity(api, nickname) {
  const result = await api("/api/auth/identity", { method: "POST", body: JSON.stringify({ nickname, session_token: getAuthToken() || null }) });
  setNickname(result.nickname); return result;
}
