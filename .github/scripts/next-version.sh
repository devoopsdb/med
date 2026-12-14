#!/usr/bin/env bash
# Определяет версию следующего релиза и пишет результат в GITHUB_OUTPUT.
#
# Базовая точка — последний тег, а не version в файлах: если сборка упала
# после бампа, следующий запуск возьмёт ту же версию, а не следующую.
set -euo pipefail

input="${INPUT_VERSION:-}"
input="${input#v}"
input="${input#V}"

if [[ -n "$input" && ! "$input" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "::error::Версия должна быть в формате x.y.z, получено: $input"
  exit 1
fi

last_tag="$(git tag --list 'v[0-9]*' --sort=-v:refname | head -n 1 || true)"

if [[ -n "$input" ]]; then
  version="$input"
elif [[ -z "$last_tag" ]]; then
  version="1.0.0"
else
  core="${last_tag#v}"
  major="${core%%.*}"
  rest="${core#*.}"
  minor="${rest%%.*}"
  version="${major}.$((minor + 1)).0"
fi

tag="v${version}"
skip=false

# Повторный запуск на том же коммите не должен перезаписывать выпущенный релиз.
if git rev-parse --quiet --verify "refs/tags/${tag}" >/dev/null; then
  echo "Тег ${tag} уже существует — релиз пропускаем"
  skip=true
fi

{
  echo "version=${version}"
  echo "tag=${tag}"
  echo "skip=${skip}"
} >> "$GITHUB_OUTPUT"

echo "Версия: ${version}, тег: ${tag}, пропуск: ${skip}"
