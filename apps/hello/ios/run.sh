#!/usr/bin/env bash
# Build apps/hello for iOS and bundle it as Hello.app.
#
#   apps/hello/ios/run.sh                     simulator build, bundled
#   apps/hello/ios/run.sh --launch            ...installed and launched in a simulator
#   apps/hello/ios/run.sh --launch --screenshot out.png
#   apps/hello/ios/run.sh --device            device build, signed with $IOS_SIGN_IDENTITY
#
# A simulator launch boots $IOS_SIMULATOR (a device UDID or name), or the first
# available iPhone, without opening Simulator.app. Other arguments go to cargo.

set -euo pipefail

root="$(git rev-parse --show-toplevel)"
target=aarch64-apple-ios-sim
launch=false
screenshot=""
cargo_args=()
while (($#)); do
    case "$1" in
        --device) target=aarch64-apple-ios ;;
        --launch) launch=true ;;
        --screenshot) screenshot="$2"; shift ;;
        *) cargo_args+=("$1") ;;
    esac
    shift
done

cd "$root"
output="$(mktemp)"
trap 'rm -f "$output"' EXIT
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build -p hello --target "$target" \
    --message-format=json-render-diagnostics ${cargo_args[@]+"${cargo_args[@]}"} > "$output"
executable="$(python3 - "$output" <<'PY'
import json, sys
with open(sys.argv[1]) as lines:
    found = [
        event["executable"]
        for event in map(json.loads, lines)
        if event.get("reason") == "compiler-artifact"
        and event.get("target", {}).get("name") == "hello"
        and event.get("executable")
    ]
if len(found) != 1:
    sys.exit("expected one hello executable in cargo's output")
print(found[0])
PY
)"

app="$(dirname "$executable")/Hello.app"
rm -rf "$app"
mkdir -p "$app"
cp "$executable" "$app/hello"
cp "$root/apps/hello/ios/Info.plist" "$app/Info.plist"
if [[ "$target" == aarch64-apple-ios-sim ]]; then
    codesign --force --sign - "$app"
elif [[ -n "${IOS_SIGN_IDENTITY:-}" ]]; then
    codesign --force --sign "$IOS_SIGN_IDENTITY" "$app"
else
    echo "unsigned: set IOS_SIGN_IDENTITY to sign the device build" >&2
fi
echo "$app"

if [[ "$launch" == true ]]; then
    [[ "$target" == aarch64-apple-ios-sim ]] || { echo "--launch runs in a simulator" >&2; exit 1; }
    device="${IOS_SIMULATOR:-$(xcrun simctl list devices available -j | python3 -c '
import json, sys
devices = json.load(sys.stdin)["devices"]
print(next(d["udid"] for runtime, ds in devices.items() if "iOS" in runtime for d in ds if "iPhone" in d["name"]))
')}"
    xcrun simctl boot "$device" 2>/dev/null || true
    xcrun simctl bootstatus "$device" -b > /dev/null
    xcrun simctl install "$device" "$app"
    xcrun simctl launch --terminate-running-process "$device" dev.bezel.hello
    if [[ -n "$screenshot" ]]; then
        sleep 5
        xcrun simctl io "$device" screenshot "$screenshot"
    fi
fi
