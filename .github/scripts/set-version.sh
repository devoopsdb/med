#!/usr/bin/env bash
# Проставляет версию во все четыре файла, где она живёт:
# package.json и package-lock.json (npm), src-tauri/Cargo.toml и Cargo.lock.
# Тег не ставит — это делает tauri-action при публикации релиза.
set -euo pipefail

version="${1:-}"

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "::error::Ожидается версия x.y.z, получено: '${version}'"
  exit 1
fi

npm version "$version" --no-git-tag-version --allow-same-version >/dev/null

node - "$version" <<'NODE'
const fs = require("fs");
const version = process.argv[2];

// Cargo.toml: меняется только первый version в [package]. Версии зависимостей
// записаны внутри { ... } и под ^version не попадают.
const manifestPath = "src-tauri/Cargo.toml";
const manifest = fs.readFileSync(manifestPath, "utf8");
const manifestVersion = /^version = "[^"]*"/m;
if (!manifestVersion.test(manifest)) {
  throw new Error("в src-tauri/Cargo.toml не найдено поле version");
}
const patchedManifest = manifest.replace(
  manifestVersion,
  `version = "${version}"`,
);
fs.writeFileSync(manifestPath, patchedManifest);

// Cargo.lock: локальный пакет med описан отдельным блоком [[package]].
const lockPath = "src-tauri/Cargo.lock";
const lock = fs.readFileSync(lockPath, "utf8");
const block = /(\[\[package\]\]\nname = "med"\nversion = ")[^"]*"/;
if (!block.test(lock)) {
  throw new Error('в src-tauri/Cargo.lock нет блока [[package]] с name = "med"');
}
fs.writeFileSync(lockPath, lock.replace(block, `$1${version}"`));
NODE

echo "Версия ${version} записана: package.json, package-lock.json, src-tauri/Cargo.toml, src-tauri/Cargo.lock"
