#!/bin/bash

# Uniswap V2 MCP 协议测试脚本
# 通过 MCP 协议与 mcp_server 通信，测试 Uniswap V2 完整流程

set -e

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m'

# 配置
RPC_URL="http://localhost:8545"
MCP_PORT="8081"
PRIVATE_KEY="0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"
SIGNER_ADDRESS="0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"

# 日志函数
log_info() { echo -e "${BLUE}[INFO]${NC} $1"; }
log_success() { echo -e "${GREEN}[✓]${NC} $1"; }
log_error() { echo -e "${RED}[✗]${NC} $1"; }
log_header() {
    echo ""
    echo -e "${PURPLE}================================${NC}"
    echo -e "${PURPLE}$1${NC}"
    echo -e "${PURPLE}================================${NC}"
}

# MCP 调用函数
mcp_call() {
    local tool_name=$1
    local arguments=$2
    local request_id=$((RANDOM % 10000))
    
    local request=$(cat <<EOF
{"jsonrpc":"2.0","id":${request_id},"method":"tools/call","params":{"name":"${tool_name}","arguments":${arguments}}}
EOF
)
    
    # 使用 nc 发送请求并接收响应
    local response=$(echo "$request" | nc -w 5 localhost $MCP_PORT)
    
    echo "$response"
}

# 从响应中提取文本内容
extract_text() {
    local response=$1
    echo "$response" | jq -r '.result.content[0].text // empty'
}

# 从文本中提取字段值
extract_field() {
    local text=$1
    local field=$2
    echo "$text" | jq -r ".${field} // empty"
}

# 检查依赖
check_dependencies() {
    log_header "检查依赖"
    
    for cmd in jq nc curl cargo; do
        if ! command -v $cmd &> /dev/null; then
            log_error "$cmd 未安装"
            exit 1
        fi
        log_success "$cmd 已安装"
    done
}

# 检查 Anvil
check_anvil() {
    log_header "检查 Anvil 节点"
    
    if ! curl -s --max-time 3 -X POST \
        -H "Content-Type: application/json" \
        -d '{"jsonrpc":"2.0","method":"eth_blockNumber","params":[],"id":1}' \
        $RPC_URL > /dev/null; then
        log_error "Anvil 节点未运行"
        log_info "请运行: ./scripts/start_anvil_fork.sh"
        exit 1
    fi
    
    log_success "Anvil 节点运行正常"
}

# 启动 MCP Server
start_mcp_server() {
    log_header "启动 MCP Server"
    
    # 检查端口是否被占用
    if lsof -Pi :$MCP_PORT -sTCP:LISTEN -t >/dev/null 2>&1; then
        log_info "端口 $MCP_PORT 已被占用，尝试停止旧进程..."
        lsof -ti:$MCP_PORT | xargs kill -9 2>/dev/null || true
        sleep 2
    fi
    
    # 启动服务器（后台运行）
    log_info "启动 MCP Server (端口: $MCP_PORT)..."
    cargo run --release -- \
        --rpc-url $RPC_URL \
        --mcp-port $MCP_PORT \
        --private-key $PRIVATE_KEY \
        > /tmp/mcp_server.log 2>&1 &
    
    MCP_SERVER_PID=$!
    log_info "MCP Server PID: $MCP_SERVER_PID"
    
    # 等待服务器启动
    log_info "等待 MCP Server 就绪..."
    for i in {1..30}; do
        if nc -z localhost $MCP_PORT 2>/dev/null; then
            log_success "MCP Server 已就绪"
            return 0
        fi
        sleep 1
    done
    
    log_error "MCP Server 启动超时"
    log_info "查看日志: /tmp/mcp_server.log"
    exit 1
}

# 停止 MCP Server
stop_mcp_server() {
    if [ ! -z "$MCP_SERVER_PID" ]; then
        log_info "停止 MCP Server (PID: $MCP_SERVER_PID)..."
        kill $MCP_SERVER_PID 2>/dev/null || true
        sleep 2
    fi
}

# 测试流程
run_tests() {
    log_header "开始 Uniswap V2 MCP 测试"
    
    # 步骤1: 部署 TokenA（带初始供应量）
    log_header "[1] 部署 TokenA"
    # 部署时直接铸造 1000 tokens = 1000 * 10^18
    local initial_supply="1000000000000000000000"
    local response=$(mcp_call "deploy_erc20" "{\"name\":\"TokenA\",\"symbol\":\"TKA\",\"initial_supply\":\"$initial_supply\"}")
    local token_a_text=$(extract_text "$response")
    TOKEN_A=$(extract_field "$token_a_text" "contract_address" | tr -d '"')
    
    if [ -z "$TOKEN_A" ]; then
        log_error "TokenA 部署失败"
        echo "Response: $response"
        exit 1
    fi
    
    log_success "TokenA 部署成功: $TOKEN_A (初始供应量: 1000 tokens)"
    
    # 步骤2: 部署 TokenB（带初始供应量）
    log_header "[2] 部署 TokenB"
    response=$(mcp_call "deploy_erc20" "{\"name\":\"TokenB\",\"symbol\":\"TKB\",\"initial_supply\":\"$initial_supply\"}")
    local token_b_text=$(extract_text "$response")
    TOKEN_B=$(extract_field "$token_b_text" "contract_address" | tr -d '"')
    
    if [ -z "$TOKEN_B" ]; then
        log_error "TokenB 部署失败"
        echo "Response: $response"
        exit 1
    fi
    
    log_success "TokenB 部署成功: $TOKEN_B (初始供应量: 1000 tokens)"
    
    # 等待部署确认
    log_info "等待合约部署确认..."
    sleep 6
    
    # 步骤3: 查询初始余额
    log_header "[3] 查询初始余额"
    response=$(mcp_call "balance_erc20" "{\"contract_address\":\"$TOKEN_A\",\"address\":\"$SIGNER_ADDRESS\"}")
    local balance_a_text=$(extract_text "$response")
    local balance_a=$(extract_field "$balance_a_text" "balance" | tr -d '"')
    log_info "TokenA 初始余额: $balance_a"
    
    response=$(mcp_call "balance_erc20" "{\"contract_address\":\"$TOKEN_B\",\"address\":\"$SIGNER_ADDRESS\"}")
    local balance_b_text=$(extract_text "$response")
    local balance_b=$(extract_field "$balance_b_text" "balance" | tr -d '"')
    log_info "TokenB 初始余额: $balance_b"
    
    # 步骤4: 尝试查询池子初始状态（可能不存在）
    log_header "[4] 查询流动性池初始状态"
    response=$(mcp_call "get_uniswap_pair_info" "{\"token_a\":\"$TOKEN_A\",\"token_b\":\"$TOKEN_B\"}")
    
    if echo "$response" | grep -q "交易对不存在"; then
        log_info "交易对尚不存在（正常）"
    else
        log_info "池子状态:"
        echo "$response" | jq '.'
    fi
    
    # 步骤5: 添加流动性
    log_header "[5] 添加流动性"
    local liquidity_a="10000000000000000000"  # 10 tokens
    local liquidity_b="20000000000000000000"  # 20 tokens
    
    log_info "添加: 10 TokenA + 20 TokenB"
    response=$(mcp_call "uniswap_add_liquidity" "{\"token_a\":\"$TOKEN_A\",\"token_b\":\"$TOKEN_B\",\"amount_a\":\"$liquidity_a\",\"amount_b\":\"$liquidity_b\",\"slippage_percent\":1}")
    
    if echo "$response" | grep -q "success"; then
        log_success "添加流动性成功"
        local tx_hash=$(extract_field "$(extract_text "$response")" "transaction_hash" | tr -d '"')
        log_info "交易哈希: $tx_hash"
    else
        log_error "添加流动性失败"
        echo "$response" | jq '.'
        exit 1
    fi
    
    # 等待交易确认
    log_info "等待交易确认..."
    sleep 6
    
    # 步骤6: 查询添加流动性后的池子状态
    log_header "[6] 查询添加流动性后的池子状态"
    response=$(mcp_call "get_uniswap_pair_info" "{\"token_a\":\"$TOKEN_A\",\"token_b\":\"$TOKEN_B\"}")
    local pair_info_text=$(extract_text "$response")
    
    log_info "池子信息:"
    echo "$pair_info_text" | jq '.'
    
    # 使用正确的 jq 路径提取值
    local reserve_a=$(echo "$pair_info_text" | jq -r '.reserves.token_a.readable // empty')
    local reserve_b=$(echo "$pair_info_text" | jq -r '.reserves.token_b.readable // empty')
    local price_a_to_b=$(echo "$pair_info_text" | jq -r '.prices.token_a_to_token_b // empty')
    
    log_success "TokenA 储备量: $reserve_a"
    log_success "TokenB 储备量: $reserve_b"
    log_success "TokenA/TokenB 价格: $price_a_to_b"
    
    # 步骤7: 查询添加流动性后的余额
    log_header "[7] 查询添加流动性后的余额"
    response=$(mcp_call "balance_erc20" "{\"contract_address\":\"$TOKEN_A\",\"address\":\"$SIGNER_ADDRESS\"}")
    balance_a_text=$(extract_text "$response")
    balance_a=$(extract_field "$balance_a_text" "balance" | tr -d '"')
    log_info "TokenA 余额: $balance_a"
    
    response=$(mcp_call "balance_erc20" "{\"contract_address\":\"$TOKEN_B\",\"address\":\"$SIGNER_ADDRESS\"}")
    balance_b_text=$(extract_text "$response")
    balance_b=$(extract_field "$balance_b_text" "balance" | tr -d '"')
    log_info "TokenB 余额: $balance_b"
    
    # 步骤8: 执行代币兑换
    log_header "[8] 执行代币兑换"
    local swap_amount="1000000000000000000"  # 1 token
    
    log_info "用 1 TokenA 兑换 TokenB"
    response=$(mcp_call "uniswap_swap_tokens" "{\"token_in\":\"$TOKEN_A\",\"token_out\":\"$TOKEN_B\",\"amount_in\":\"$swap_amount\",\"slippage_percent\":5}")
    
    if echo "$response" | grep -q "success"; then
        log_success "代币兑换成功"
        local tx_hash=$(extract_field "$(extract_text "$response")" "transaction_hash" | tr -d '"')
        log_info "交易哈希: $tx_hash"
    else
        log_error "代币兑换失败"
        echo "$response" | jq '.'
        exit 1
    fi
    
    # 等待交易确认
    log_info "等待交易确认..."
    sleep 6
    
    # 步骤9: 查询兑换后的池子状态
    log_header "[9] 查询兑换后的池子状态"
    response=$(mcp_call "get_uniswap_pair_info" "{\"token_a\":\"$TOKEN_A\",\"token_b\":\"$TOKEN_B\"}")
    pair_info_text=$(extract_text "$response")
    
    log_info "池子信息:"
    echo "$pair_info_text" | jq '.'
    
    # 使用正确的 jq 路径提取值
    local reserve_a_after=$(echo "$pair_info_text" | jq -r '.reserves.token_a.readable // empty')
    local reserve_b_after=$(echo "$pair_info_text" | jq -r '.reserves.token_b.readable // empty')
    local price_a_to_b_after=$(echo "$pair_info_text" | jq -r '.prices.token_a_to_token_b // empty')
    
    log_success "TokenA 储备量: $reserve_a → $reserve_a_after"
    log_success "TokenB 储备量: $reserve_b → $reserve_b_after"
    log_success "TokenA/TokenB 价格: $price_a_to_b → $price_a_to_b_after"
    
    # 步骤10: 查询兑换后的余额
    log_header "[10] 查询兑换后的余额"
    response=$(mcp_call "balance_erc20" "{\"contract_address\":\"$TOKEN_A\",\"address\":\"$SIGNER_ADDRESS\"}")
    local balance_a_final_text=$(extract_text "$response")
    local balance_a_final=$(extract_field "$balance_a_final_text" "balance" | tr -d '"')
    log_info "TokenA 余额: $balance_a → $balance_a_final"
    
    response=$(mcp_call "balance_erc20" "{\"contract_address\":\"$TOKEN_B\",\"address\":\"$SIGNER_ADDRESS\"}")
    local balance_b_final_text=$(extract_text "$response")
    local balance_b_final=$(extract_field "$balance_b_final_text" "balance" | tr -d '"')
    log_info "TokenB 余额: $balance_b → $balance_b_final"
}

# 主函数
main() {
    log_header "Uniswap V2 MCP 协议测试"
    
    # 设置清理陷阱
    trap stop_mcp_server EXIT
    
    check_dependencies
    check_anvil
    start_mcp_server
    run_tests
    
    log_header "测试完成！"
    log_success "✨ 所有测试通过！"
}

# 运行主函数
main

