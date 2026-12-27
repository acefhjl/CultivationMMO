#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
export IPHONEOS_DEPLOYMENT_TARGET=17.0
rustup target add aarch64-apple-ios-sim
cargo build --locked --target aarch64-apple-ios-sim --features simulator-fixture --release -p retold-ffi
mkdir -p build/lib build/pictures
cp ../../target/aarch64-apple-ios-sim/release/libretold_ffi.a build/lib/
xcodegen generate
phone=$(xcrun simctl list devices available -j | python3 -c 'import sys,json; phones=[p for os,ps in json.load(sys.stdin)["devices"].items() if "iOS" in os for p in ps];print(next(p["udid"] for name in ["iPhone 16 Pro","iPhone 17 Pro","iPhone 17"] for p in phones if p["name"]==name))')
xcrun simctl boot "$phone" || true
xcrun simctl bootstatus "$phone" -b
xcrun simctl status_bar "$phone" override --time 9:41 --batteryState charged --batteryLevel 100 --wifiBars 3
status=0
xcodebuild -project Retold.xcodeproj -scheme Retold -configuration Debug -destination "platform=iOS Simulator,id=$phone" -sdk iphonesimulator -derivedDataPath build/Sim -resultBundlePath build/Tests.xcresult -parallel-testing-enabled NO -maximum-test-execution-time-allowance 180 CODE_SIGNING_ALLOWED=YES CODE_SIGNING_REQUIRED=YES CODE_SIGN_IDENTITY=- test 2>&1 | tee build/simulator.log | grep -Ei 'error:|test case|test suite|failed|build succeeded|testing started|warning:|test succeeded' || status=$?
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
exit "$status"
