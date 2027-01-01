#!/bin/sh
# Used by docker-compose.yml. The container starts as root only to prepare the
# data directories on the first start; RustPad itself always runs as "rustpad".
#
# Only RustPad's own directories below /data are touched, never their contents
# and never the files of PostgreSQL, MySQL or Garage, which share /data.
set -u

app_user=rustpad

as_app() {
    if [ "$(id -u)" = 0 ]; then
        setpriv --reuid "$app_user" --regid "$app_user" --init-groups "$@"
    else
        "$@"
    fi
}

usable() {
    as_app test -d "$1" && as_app test -w "$1" && as_app test -x "$1"
}

# Gives one directory to the application, if it lies below /data without links.
prepare() {
    usable "$1" && return 0
    [ "$(id -u)" = 0 ] || return 0
    [ "$(realpath -m -- "$1")" = "$1" ] || return 0
    case "$1" in
        /data/*) ;;
        *) return 0 ;;
    esac
    # The application has to reach its directories through /data.
    as_app test -x /data || chown "$app_user" /data 2>/dev/null
    mkdir -p -- "$1" 2>/dev/null
    usable "$1" || chown "$app_user" "$1" 2>/dev/null
}

explain() {
    uid=$(as_app id -u)
    echo "RustPad cannot write to $1 as the user with UID $uid." >&2
    case "$1" in
        /data/*)
            echo "Run this on the Docker host in the directory with docker-compose.yml:" >&2
            echo "  sudo mkdir -p .$1 && sudo chown $uid .$1" >&2
            echo "Do not use chown -R on the whole data directory: databases keep their files there." >&2
            ;;
    esac
}

if [ "$(id -u)" = 0 ] && ! as_app true 2>/dev/null; then
    echo "RustPad cannot switch to the user \"$app_user\"; the container lacks the SETUID and SETGID capabilities." >&2
    echo "Add them, or set user: \"$(id -u "$app_user")\" for the app service in docker-compose.override.yml." >&2
    exit 1
fi

directories=""
case "${DATABASE_URL:-}" in
    sqlite:///*)
        database=${DATABASE_URL#sqlite://}
        directories=$(dirname -- "${database%%\?*}")
        ;;
esac
if [ "${STORAGE_DRIVER:-local}" = local ] && [ -n "${FILES_DIR:-}" ]; then
    directories="$directories
$FILES_DIR"
fi

while IFS= read -r directory; do
    [ -n "$directory" ] || continue
    prepare "$directory"
    usable "$directory" || explain "$directory"
done <<END
$directories
END

if [ "$(id -u)" = 0 ]; then
    HOME=$(getent passwd "$app_user" | cut -d: -f6)
    export HOME
    exec setpriv --reuid "$app_user" --regid "$app_user" --init-groups rustpad "$@"
fi
exec rustpad "$@"
