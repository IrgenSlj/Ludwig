#!/bin/sh
# Makes Ludwig.app for this Mac: a double click on a .mies file opens it with the program, so a model on this computer can
# answer in its AI window. Usage: tools/mac-app.sh [FOLDER], ~/Applications when left out. An app of ours there is replaced.
# Made and signed on the computer it runs on; one for others needs the maker's own signature (PLAN, "The offline desktop").
set -eu
cd "$(dirname "$0")/.."
id=ludwig.local
folder=${1:-"$HOME/Applications"}
app=$folder/Ludwig.app
plist=Contents/Info.plist
if [ -e "$app" ] && [ "$(plutil -extract CFBundleIdentifier raw "$app/$plist" 2>/dev/null)" != "$id" ]; then
  echo "$app is there already and is not ours: name another folder" >&2
  exit 1
fi
# Always: with the modules built only where one was missing, an old page was packed (2026-12-27).
tools/pad.sh > /dev/null
cargo build -q --release --locked -p ludwig-cli
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
new=$work/Ludwig.app
osacompile -o "$new" tools/mac-app.applescript
cp "${CARGO_TARGET_DIR:-target}/release/ludwig" "$new/Contents/Resources/ludwig"
mkdir "$new/Contents/Resources/page"
cp apps/pad/*.html apps/pad/*.css apps/pad/*.js apps/pad/*.wasm apps/pad/steel-house* apps/pad/villa-vergon* "$new/Contents/Resources/page"
set_() { plutil -replace "$1" "$2" "$3" "$new/$plist"; }
set_ CFBundleIdentifier -string "$id"
set_ CFBundleName -string Ludwig
set_ CFBundleDocumentTypes -json '[{"CFBundleTypeName":"Ludwig drawing","CFBundleTypeRole":"Editor","LSHandlerRank":"Owner","LSItemContentTypes":["ludwig.mies"]}]'
set_ UTExportedTypeDeclarations -json '[{"UTTypeIdentifier":"ludwig.mies","UTTypeDescription":"Ludwig drawing","UTTypeConformsTo":["public.data"],"UTTypeTagSpecification":{"public.filename-extension":["mies"]}}]'
codesign --force --deep --sign - "$new" 2> /dev/null
mkdir -p "$folder"
rm -rf "$app"
mv "$new" "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
echo "$app"
