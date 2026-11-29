#!/usr/bin/env bash
# Build a bezel app for iOS and bundle it, as dev.bezel.<package>.
#
#   tools/ios/run.sh hello                     simulator build, bundled
#   tools/ios/run.sh hello --launch            ...installed and launched in a simulator
#   tools/ios/run.sh hello --launch --screenshot out.png
#   tools/ios/run.sh gallery --device          device build, signed with $IOS_SIGN_IDENTITY
#
# A simulator launch boots $IOS_SIMULATOR (a device UDID or name), or the first
# available iPhone, without opening Simulator.app. Other arguments go to cargo.
# Prints the bundle's path.

set -euo pipefail

root="$(git rev-parse --show-toplevel)"
package="${1:?usage: tools/ios/run.sh <package> [--device] [--launch] [--screenshot <png>]}"
shift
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
IPHONEOS_DEPLOYMENT_TARGET=15.0 cargo build -p "$package" --bin "$package" --target "$target" \
    --message-format=json-render-diagnostics ${cargo_args[@]+"${cargo_args[@]}"} > "$output"
executable="$(python3 - "$output" "$package" <<'PY'
import json, sys
with open(sys.argv[1]) as lines:
    found = [
        event["executable"]
        for event in map(json.loads, lines)
        if event.get("reason") == "compiler-artifact"
        and event.get("target", {}).get("name") == sys.argv[2]
        and event.get("executable")
    ]
if len(found) != 1:
    sys.exit(f"expected one {sys.argv[2]} executable in cargo's output")
print(found[0])
PY
)"

name="$(tr '[:lower:]' '[:upper:]' <<< "${package:0:1}")${package:1}"
app="$(dirname "$executable")/$name.app"
rm -rf "$app"
mkdir -p "$app"
cp "$executable" "$app/$package"
sed -e "s/\$(EXECUTABLE)/$package/g" -e "s/\$(NAME)/$name/g" \
    "$root/tools/ios/Info.plist" > "$app/Info.plist"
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
    xcrun simctl launch --terminate-running-process "$device" "dev.bezel.$package"
    if [[ -n "$screenshot" ]]; then
        sleep 5
        xcrun simctl io "$device" screenshot "$screenshot"
    fi
fi
