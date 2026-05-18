#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${ROOT}"

read_env_key() {
  grep -E "^$1=" "${ROOT}/.env" 2>/dev/null | head -n1 | cut -d= -f2- | tr -d '\r' | sed 's/^["'\'']//;s/["'\'']$//'
}

for var in DEEPSEEK_API_KEY DEEPSEEK_BASE_URL DEEPSEEK_MODEL DEEPSEEK_PROVIDER \
  OPENAI_API_KEY OPENAI_BASE_URL OPENAI_MODEL; do
  val="$(read_env_key "${var}" || true)"
  [[ -n "${val:-}" ]] && export "${var}=${val}"
done

export NO_ANIMATIONS="${NO_ANIMATIONS:-1}"
exec deepseek --skip-onboarding --no-mouse-capture "$@"
