#!/bin/sh
# Makes Ludwig.app for this Mac: a double click on a .mies file opens it with the program, so a model on this computer can
# answer in its AI window. Usage: tools/mac-app.sh [--trial] [FOLDER], ~/Applications when left out. An app of ours there is
# replaced. With --trial it makes "Ludwig Trial.app", which stands beside it: a double click still opens Ludwig, and what the
# trial's page keeps is kept apart (apps/pad/own.js).
# Made and signed on the computer it runs on; one for others needs the maker's own signature (PLAN, "The offline desktop").
set -eu
cd "$(dirname "$0")/.."
name=Ludwig id=ludwig.local rank=Owner types=UTExportedTypeDeclarations
if [ "${1:-}" = --trial ]; then
  shift
  name="Ludwig Trial" id=ludwig.trial rank=Alternate types=UTImportedTypeDeclarations
fi
folder=${1:-"$HOME/Applications"}
app=$folder/$name.app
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
new=$work/$name.app
sed "s/with title \"Ludwig\"/with title \"$name\"/" tools/mac-app.applescript | osacompile -o "$new"
cp "${CARGO_TARGET_DIR:-target}/release/ludwig" "$new/Contents/Resources/ludwig"
mkdir "$new/Contents/Resources/page"
cp apps/pad/*.html apps/pad/*.css apps/pad/*.js apps/pad/*.wasm apps/pad/steel-house* "$new/Contents/Resources/page"
[ "$id" = ludwig.local ] || sed -i "" 's/<html/<html data-apart="trial"/; s/<title>Ludwig</<title>Ludwig Trial</' "$new/Contents/Resources/page/index.html"
set_() { plutil -replace "$1" "$2" "$3" "$new/$plist"; }
set_ CFBundleIdentifier -string "$id"
set_ CFBundleName -string "$name"
set_ CFBundleDocumentTypes -json '[{"CFBundleTypeName":"Ludwig drawing","CFBundleTypeRole":"Editor","LSHandlerRank":"'"$rank"'","LSItemContentTypes":["ludwig.mies"]}]'
set_ "$types" -json '[{"UTTypeIdentifier":"ludwig.mies","UTTypeDescription":"Ludwig drawing","UTTypeConformsTo":["public.data"],"UTTypeTagSpecification":{"public.filename-extension":["mies"]}}]'
codesign --force --deep --sign - "$new" 2> /dev/null
mkdir -p "$folder"
rm -rf "$app"
mv "$new" "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
echo "$app"
