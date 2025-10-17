#!/bin/bash

# Uniswap V2 Rust 模块快速测试

set -e

# 颜色
GREEN='\033[0;32m'
BLUE='\033[0;34m'
RED='\033[0;31m'
NC='\033[0m'

log() { echo -e "${BLUE}[INFO]${NC} $1"; }
success() { echo -e "${GREEN}[✓]${NC} $1"; }
error() { echo -e "${RED}[✗]${NC} $1"; }

log "Uniswap V2 Rust 模块测试"

# 检查 Anvil
if ! curl -s --max-time 3 http://localhost:8545 > /dev/null 2>&1; then
    error "Anvil 未运行，请先启动: ./scripts/start_anvil_fork.sh"
    exit 1
fi
success "Anvil 节点运行正常"

# 编译
log "编译项目..."
cargo build --example test_uniswap_v2 --release
success "编译成功"

# 运行测试
log "运行 Uniswap V2 测试..."
cargo run --example test_uniswap_v2 --release

success "✨ Uniswap V2 测试完成！"
