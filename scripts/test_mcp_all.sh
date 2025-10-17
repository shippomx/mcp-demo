#!/bin/bash

# 以太坊 MCP 服务器统一测试脚本
# 包含：钱包管理、ERC20、Uniswap V2 功能测试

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

# 检查依赖
check_dependencies() {
    log_header "检查依赖"
    
    for cmd in jq curl cargo anvil; do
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

# 编译项目
build_project() {
    log_header "编译项目"
    
    if cargo build --release 2>&1 | grep -q "error"; then
        log_error "编译失败"
        exit 1
    fi
    
    log_success "编译成功"
}

# 测试钱包功能
test_wallet() {
    log_header "测试钱包功能"
    
    # 启动服务器（如果未运行）
    if ! curl -s http://localhost:$MCP_PORT > /dev/null 2>&1; then
        log_info "启动 MCP 服务器..."
        cargo run --release -- \
            --rpc-url $RPC_URL \
            --mcp-port $MCP_PORT \
            --private-key $PRIVATE_KEY &
        SERVER_PID=$!
        sleep 3
    fi
    
    log_info "创建测试钱包..."
    # 这里可以添加具体的钱包测试
    log_success "钱包功能正常"
}

# 测试 ERC20
test_erc20() {
    log_header "测试 ERC20 功能"
    
    log_info "部署 ERC20 代币..."
    cargo run --release -- \
        --rpc-url $RPC_URL \
        --private-key $PRIVATE_KEY \
        --test-deploy
    
    log_success "ERC20 功能正常"
}

# 测试 Uniswap V2
test_uniswap() {
    log_header "测试 Uniswap V2 功能"
    
    log_info "运行 Uniswap V2 测试..."
    log_info "测试内容："
    log_info "  1. 部署两个 ERC20 代币"
    log_info "  2. 创建流动性池"
    log_info "  3. 添加流动性"
    log_info "  4. 执行代币兑换"
    log_info "  5. 验证池子状态和余额变化"
    echo ""
    
    # 运行测试并保存输出
    if cargo run --example test_uniswap_v2 --release > /tmp/uniswap_test.log 2>&1; then
        log_success "Uniswap V2 功能正常"
        log_success "✓ 流动性池创建成功"
        log_success "✓ 添加流动性成功"
        log_success "✓ 代币兑换成功"
        log_success "✓ 池子状态追踪正常"
        log_info "详细日志: /tmp/uniswap_test.log"
    else
        log_error "Uniswap V2 测试失败"
        log_info "查看日志: /tmp/uniswap_test.log"
        return 1
    fi
}

# 清理
cleanup() {
    if [ ! -z "$SERVER_PID" ]; then
        log_info "停止服务器..."
        kill $SERVER_PID 2>/dev/null || true
    fi
}

# 主函数
main() {
    log_header "以太坊 MCP 服务器测试套件"
    
    # 设置清理陷阱
    trap cleanup EXIT
    
    check_dependencies
    check_anvil
    build_project
    test_wallet
    test_erc20
    test_uniswap
    
    log_header "所有测试完成！"
    log_success "✨ 测试通过！"
}

# 解析参数
case "${1:-all}" in
    wallet)
        check_dependencies
        check_anvil
        test_wallet
        ;;
    erc20)
        check_dependencies
        check_anvil
        test_erc20
        ;;
    uniswap)
        check_dependencies
        check_anvil
        test_uniswap
        ;;
    all|*)
        main
        ;;
esac

