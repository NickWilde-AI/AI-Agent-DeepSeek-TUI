#!/usr/bin/env bash
# 安装 AI-Agent-DeepSeek-TUI（优先从源码编译以包含 Tabby 抗闪烁修复）
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
NPM_PKG="${ROOT}/npm/deepseek-tui"
NPM_REGISTRY="${NPM_REGISTRY:-https://registry.npmmirror.com}"
CLEAN_PATH="${HOME}/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin"

echo "==> AI-Agent-DeepSeek-TUI 安装"

if [[ -f "${ROOT}/.env.example" ]] && [[ ! -f "${ROOT}/.env" ]]; then
  cp "${ROOT}/.env.example" "${ROOT}/.env"
fi

install_from_source() {
  export PATH="${CLEAN_PATH}:$PATH"
  [[ -f "${HOME}/.cargo/env" ]] && source "${HOME}/.cargo/env"
  command -v cargo >/dev/null || return 1
  echo "==> 从源码编译（含 Tabby terminal_compat 修复）..."
  cd "${ROOT}"
  cargo install --path crates/cli --locked --force
  cargo install --path crates/tui --locked --force
  return 0
}

install_from_npm() {
  echo "==> 使用 npm 安装预编译二进制（不含本仓库 Tabby 补丁，建议安装 Rust 后重跑 install.sh）"
  cd "${NPM_PKG}"
  npm install --registry="${NPM_REGISTRY}"
  npm link --registry="${NPM_REGISTRY}"
}

if install_from_source; then
  echo "==> 已安装带 Tabby 修复的 deepseek / deepseek-tui"
else
  install_from_npm
fi

deepseek setup --tools --plugins 2>/dev/null || true
mkdir -p "${HOME}/.deepseek"
touch "${HOME}/.deepseek/.onboarded" 2>/dev/null || true
deepseek --version
echo ""
echo "Tabby 用户: ${ROOT}/start-tabby.sh"
