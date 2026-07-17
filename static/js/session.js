export function passwordKey(workspaceSlug) { return `rustpad:workspace:${workspaceSlug}:password`; }
export function getPassword(workspaceSlug) { return sessionStorage.getItem(passwordKey(workspaceSlug)) || ""; }
export function setPassword(workspaceSlug, password) {
  if (password) sessionStorage.setItem(passwordKey(workspaceSlug), password);
  else sessionStorage.removeItem(passwordKey(workspaceSlug));
}
