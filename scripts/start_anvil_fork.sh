#!/bin/bash

# Anvil Fork 主网启动脚本
# 
# 使用方式：
# 1. 设置你的 RPC URL（可选）
# 2. 运行此脚本: ./start_anvil_fork.sh

set -e

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
NC='\033[0m'

log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

log_warning() {
    echo -e "${YELLOW}[WARNING]${NC} $1"
}

log_header() {
    echo -e "${PURPLE}================================${NC}"
    echo -e "${PURPLE}$1${NC}"
    echo -e "${PURPLE}================================${NC}"
}

log_header "Anvil Fork 主网启动脚本"

# 检查 anvil 是否已安装
if ! command -v anvil &> /dev/null; then
    log_error "Anvil 未安装"
    log_info "请安装 Foundry: curl -L https://foundry.paradigm.xyz | bash"
    exit 1
fi

# 检查是否已有 Anvil 在运行
if lsof -Pi :8545 -sTCP:LISTEN -t >/dev/null 2>&1; then
    log_warning "端口 8545 已被占用"
    log_info "正在检查是否为 Anvil 进程..."
    
    PID=$(lsof -Pi :8545 -sTCP:LISTEN -t)
    PROCESS=$(ps -p $PID -o comm=)
    
    log_info "占用端口的进程: $PROCESS (PID: $PID)"
    
    read -p "是否要停止该进程？(y/n): " -n 1 -r
    echo
    if [[ $REPLY =~ ^[Yy]$ ]]; then
        kill $PID
        log_success "已停止进程 $PID"
        sleep 2
    else
        log_error "请手动停止端口 8545 的进程后再运行此脚本"
        exit 1
    fi
fi

# RPC URL 选项
log_info "选择 RPC 提供商:"
echo "1) Infura (需要 API Key)"
echo "2) Alchemy (需要 API Key)"
echo "3) 公共 RPC - ethereum.publicnode.com (免费，可能较慢)"
echo "4) 公共 RPC - Ankr (免费，可能有限制)"
echo "5) 自定义 RPC URL"

read -p "请选择 (1-5, 默认 3): " choice
choice=${choice:-3}

case $choice in
    1)
        read -p "请输入 Infura API Key: " api_key
        RPC_URL="https://mainnet.infura.io/v3/6ce4307fdc3f465fa82ae02003d3031e"
        ;;
    2)
        read -p "请输入 Alchemy API Key: " api_key
        RPC_URL="https://eth-mainnet.alchemyapi.io/v2/$api_key"
        ;;
    3)
        RPC_URL="https://ethereum.publicnode.com"
        log_warning "使用公共 RPC，可能有速率限制"
        ;;
    4)
        RPC_URL="https://rpc.ankr.com/eth"
        log_warning "使用 Ankr 公共 RPC，可能有速率限制"
        ;;
    5)
        read -p "请输入自定义 RPC URL: " RPC_URL
        ;;
    *)
        log_error "无效选择"
        exit 1
        ;;
esac

log_info "使用 RPC URL: ${RPC_URL:0:50}..."
log_info "正在启动 Anvil fork 主网..."
log_info ""
log_warning "提示: 按 Ctrl+C 可停止 Anvil"
log_info ""

# 启动 Anvil
anvil --fork-url "$RPC_URL"

