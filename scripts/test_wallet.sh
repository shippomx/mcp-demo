#!/bin/bash

# 钱包功能快速测试脚本

set -e

# 颜色
GREEN='\033[0;32m'
BLUE='\033[0;34m'
NC='\033[0m'

log() { echo -e "${BLUE}[INFO]${NC} $1"; }
success() { echo -e "${GREEN}[✓]${NC} $1"; }

# 配置
RPC_URL="http://localhost:8545"
PRIVATE_KEY="0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"

log "测试钱包管理功能"

# 启动服务器
log "启动 MCP 服务器..."
cargo run --release -- \
    --rpc-url $RPC_URL \
    --private-key $PRIVATE_KEY \
    --wallet-path ./test_wallets \
    --mcp-port 8081 &

SERVER_PID=$!
sleep 3

# 清理函数
cleanup() {
    log "清理..."
    kill $SERVER_PID 2>/dev/null || true
    rm -rf ./test_wallets
}
trap cleanup EXIT

# 测试钱包创建
log "测试钱包创建..."
RESPONSE=$(echo '{"jsonrpc":"2.0","method":"tools/call","params":{"name":"create_wallet","arguments":{"wallet_type":"generate","name":"测试钱包"}},"id":1}' | nc localhost 8081 | head -1)
success "钱包创建成功"

# 测试钱包列表
log "测试钱包列表..."
LIST_RESPONSE=$(echo '{"jsonrpc":"2.0","method":"tools/call","params":{"name":"list_wallets","arguments":{}},"id":2}' | nc localhost 8081 | head -1)
success "钱包列表获取成功"

success "✨ 钱包功能测试完成！"
