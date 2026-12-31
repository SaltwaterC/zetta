#!/usr/bin/env bash
# The update site, https://zetta.saltwaterc.net: what installed copies of Zetta
# ask for the newest release. The packages themselves are on GitHub.
#
#   scripts/update-site.sh fetch DIR
#       Saves each channel's live manifest as DIR/CHANNEL/zetta-update.json,
#       for `zetta-release site` to carry forward.
#   scripts/update-site.sh deploy DIR
#       Replaces the site with DIR and waits until it is being served. Needs a
#       ShipStatic API key in SHIP_TOKEN: a deploy token cannot link a domain.
#
# Plain requests rather than ShipStatic's own tool, so that no package fetched
# at release time ever runs beside the key.
set -euo pipefail

domain=${UPDATE_SITE_DOMAIN:-zetta.saltwaterc.net}
api=${SHIPSTATIC_API:-https://api.shipstatic.com}
manifest=zetta-update.json

fail() {
	echo "$0: $*" >&2
	exit 1
}

# Prints the status URL answers with, saving the body in FILE. Anything that is
# not an answer, such as a timeout, stops the script: it must not be taken for
# "there is no release", which would drop a channel.
request() {
	curl -sS --retry 5 --retry-all-errors --max-time 60 -o "$2" -w '%{http_code}' "$1"
}

fetch() {
	local directory=$1 channel status
	mkdir -p "$directory"
	status=$(request "https://$domain/latest.json" "$directory/latest.json")
	case "$status" in
	200) ;;
	404)
		echo "::warning::https://$domain has no releases yet; publishing the first one"
		rm -f "$directory/latest.json"
		return
		;;
	*) fail "https://$domain/latest.json answered $status" ;;
	esac
	for channel in stable beta; do
		jq -e --arg channel "$channel" 'has($channel)' "$directory/latest.json" >/dev/null || continue
		mkdir -p "$directory/$channel"
		status=$(request "https://$domain/$channel/$manifest" "$directory/$channel/$manifest")
		[ "$status" = 200 ] || fail "https://$domain/$channel/$manifest answered $status, but latest.json lists $channel"
		echo "$channel: $(jq -r --arg channel "$channel" '.[$channel].version' "$directory/latest.json")"
	done
}

# Calls the API with the key read from a file descriptor, not an argument that
# every process on the machine could read. Prints the body; fails with it.
call() {
	curl -sS --fail-with-body --max-time 120 -H @<(printf 'Authorization: Bearer %s\n' "$SHIP_TOKEN") "$@"
}

deploy() {
	local directory=$1 path deployment response
	local -a files=()
	[ -n "${SHIP_TOKEN:-}" ] || fail "SHIP_TOKEN is not set"
	[ -s "$directory/index.html" ] || fail "$directory has no index.html, which ShipStatic requires"
	[ -s "$directory/latest.json" ] || fail "$directory has no latest.json; it was not made by zetta-release site"
	while IFS= read -r path; do
		files+=(-F "files[]=@$directory/$path;filename=$path")
	done < <(cd "$directory" && find . -type f | sed 's|^\./||' | LC_ALL=C sort)

	response=$(call "${files[@]}" "$api/deployments") || fail "uploading the site failed: $response"
	deployment=$(jq -er .deployment <<<"$response") || fail "unexpected answer to the upload: $response"
	echo "Uploaded $deployment"
	response=$(call -X PUT -H 'Content-Type: application/json' \
		-d "$(jq -nc --arg deployment "$deployment" '{$deployment}')" "$api/domains/$domain") ||
		fail "linking $domain to $deployment failed: $response"
	echo "Linked $domain: $(jq -r .status <<<"$response")"

	# Longer than the 60 seconds a 404 is cached for.
	for path in latest.json $(cd "$directory" && ls -d stable/$manifest beta/$manifest 2>/dev/null); do
		for attempt in $(seq 1 30); do
			if curl -sS --max-time 30 "https://$domain/$path" | cmp -s - "$directory/$path"; then
				echo "https://$domain/$path is up to date"
				continue 2
			fi
			sleep 5
		done
		fail "https://$domain/$path is still not what was deployed after $attempt attempts"
	done
}

case "${1:-}:$#" in
fetch:2) fetch "$2" ;;
deploy:2) deploy "$2" ;;
*)
	sed -n '2,/^set -/s/^# \{0,1\}//p' "$0" >&2
	exit 2
	;;
esac
