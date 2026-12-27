#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export IPHONEOS_DEPLOYMENT_TARGET=17.0
# rustc names the Intel simulator target differently. Keep Xcode, Rust and
# the UI test host on the same architecture without changing the phone build.
arch=$(uname -m)
case "$arch" in
    x86_64) target=x86_64-apple-ios ;;
    arm64) target=aarch64-apple-ios-sim ;;
    *) echo "Unexpected simulator host: $arch"; exit 1 ;;
esac
if [[ ${1:-} == boot ]]; then
mkdir -p build
# A runtime visible to simctl may not be eligible for this particular
# scheme. Pick the newest matching iPhone from Xcode's eligible list.
xcodebuild -project Retold.xcodeproj -scheme Retold -showdestinations 2>&1 | tee build/destinations.log
phone=$(python3 - <<'PY'
from pathlib import Path
import re
text = Path('build/destinations.log').read_text().split('Ineligible destinations')[0]
options=[]
for line in text.splitlines():
    if 'platform:iOS Simulator' not in line: continue
    device = re.search(r'name:\s*iPhone (16 Pro|17 Pro|17)\s*[,}]',line)
    uid = re.search(r'id:\s*([0-9A-Fa-f-]{36})',line)
    os = re.search(r'OS:\s*([0-9.]+)',line)
    if uid and device and os:
        options.append((tuple(map(int,os[1].split('.'))),device[1],uid[1]))
if not options: raise SystemExit('No compatible simulator found by Xcode')
print(max(options)[2])
PY
)
echo "$phone" > build/device
xcrun simctl boot "$phone" || true
exit 0
fi
if [[ ${1:-} == engine ]]; then
# Do not compile the engine during the simulator's first-boot migrations.
# Avoid device-only whole-program optimization in the simulator debug build.
rustup target add "$target"
export CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
cargo build --locked --target "$target" --features simulator-fixture --release -p retold-ffi
mkdir -p build/lib build/pictures
cp "../../target/$target/release/libretold_ffi.a" build/lib/
exit 0
fi
if [[ ${1:-} == build ]]; then
# Expose only the test app's Documents folder to the real Files provider.
# No debug files or document-sharing settings in the signed device product.
python3 - <<'PYDOCS'
from pathlib import Path
p=Path('project.yml')
s=p.read_text().replace('        LSRequiresIPhoneOS: true','        LSRequiresIPhoneOS: true\n        UIFileSharingEnabled: true\n        LSSupportsOpeningDocumentsInPlace: true')
p.write_text(s)
PYDOCS
xcodegen generate
xcodebuild -project Retold.xcodeproj -scheme Retold -configuration Debug -destination "generic/platform=iOS Simulator" -sdk iphonesimulator ARCHS="$arch" -derivedDataPath build/Sim CODE_SIGNING_ALLOWED=YES CODE_SIGNING_REQUIRED=YES CODE_SIGN_IDENTITY=- build-for-testing 2>&1 | tee build/compile.log | grep -Ei 'error:|failed|succeeded|warning:'
exit 0
fi
if [[ ${1:-} == pictures && ! -e build/device ]]; then exit 0; fi
phone=$(cat build/device)
if [[ ${1:-} == warm ]]; then
xcrun simctl bootstatus "$phone" -b
xcrun simctl status_bar "$phone" override --time 9:41 --batteryState charged --batteryLevel 100 --wifiBars 3
# Let SpringBoard launch the real library and finish first-run work before
# the UI test host starts waiting for accessibility notifications.
xcrun simctl install "$phone" build/Sim/Build/Products/Debug-iphonesimulator/Retold.app
xcrun simctl launch "$phone" dev.retold.app
for i in 1 2 3; do echo "Warming simulator ($i/3)"; sleep 15; done
xcrun simctl terminate "$phone" dev.retold.app
exit 0
fi
if [[ ${1:-} == test ]]; then
status=0
# Run the exact UI test bundle just compiled for this host.
testplan=$(find build/Sim/Build/Products -name '*.xctestrun' -print | head -1)
test -n "$testplan"
run_tests() {
    xcodebuild -xctestrun "$testplan" -destination "platform=iOS Simulator,id=$phone" \
      -destination-timeout 120 -resultBundlePath build/Tests.xcresult -parallel-testing-enabled NO \
      -maximum-test-execution-time-allowance 540 -test-timeouts-enabled YES test-without-building 2>&1 \
      | tee build/simulator.log | grep -Ei 'error:|test case|test suite|failed|build succeeded|testing started|warning:|test succeeded'
}
run_tests || status=$?
# Retry startup only if not a single test ran. Never hide an assertion failure.
if [[ $status -ne 0 ]] && ! grep -q 'Test Case ' build/simulator.log && grep -q 'Timed out waiting for AX loaded notification' build/simulator.log; then
    echo 'Cold simulator did not bring up accessibility. Retrying the same test bundle.'
    mv build/simulator.log build/initial-boot.log
    mv build/Tests.xcresult build/Startup.xcresult
    status=0
    run_tests || status=$?
fi
exit "$status"
fi
if [[ ${1:-} != pictures ]]; then exit 2; fi
if [ -d build/Tests.xcresult ]; then
    xcrun xcresulttool export attachments --path build/Tests.xcresult --output-path build/export
    python3 - <<'PY'
import json, subprocess, pathlib,re,shutil
out=pathlib.Path('build/export'); pictures=pathlib.Path('build/pictures')
for test in json.loads((out/'manifest.json').read_text()):
 for a in test['attachments']:
  f=out/a['exportedFileName']; name=a.get('suggestedHumanReadableName',''); print(name,f)
  match=re.search(r'retold-([a-z]+)',name)
  if match:subprocess.run(['sips','-Z','874',str(f),'--out',str(pictures/(match[1]+'.png'))],check=True)
  elif f.suffix.lower() in ['.png','.jpeg','.jpg']:shutil.copy(f,pictures/f.name)
PY
fi
if ! grep -q 'TEST.*SUCCEEDED' build/simulator.log; then
  xcrun simctl io "$phone" screenshot --type=png build/pictures/last.png || true
fi
