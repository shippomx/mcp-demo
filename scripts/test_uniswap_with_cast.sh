#!/bin/bash

# 最终修复的 Uniswap V2 完整功能测试脚本
# 包含所有修复：授权金额、池子信息显示、交易对地址提取等

set -e

# 颜色定义
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
PURPLE='\033[0;35m'
CYAN='\033[0;36m'
NC='\033[0m' # No Color

# 配置常量
ROUTER_ADDRESS="0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D"
FACTORY_ADDRESS="0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f"
WETH_ADDRESS="0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"
USER_ADDRESS="0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"
PRIVATE_KEY="0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80"

# 全局变量
MUSDC_ADDRESS=""
MDAI_ADDRESS=""
PAIR_ADDRESS=""

# 日志函数
log_info() {
    echo -e "${BLUE}[INFO]${NC} $1"
}

log_success() {
    echo -e "${GREEN}[SUCCESS]${NC} $1"
}

log_warning() {
    echo -e "${YELLOW}[WARNING]${NC} $1"
}

log_error() {
    echo -e "${RED}[ERROR]${NC} $1"
}

log_debug() {
    echo -e "${CYAN}[DEBUG]${NC} $1"
}

log_header() {
    echo -e "${PURPLE}================================${NC}"
    echo -e "${PURPLE}$1${NC}"
    echo -e "${PURPLE}================================${NC}"
}

# 检查依赖
check_dependencies() {
    log_info "检查依赖..."
    
    if ! command -v jq &> /dev/null; then
        log_error "jq 未安装，请先安装 jq"
        exit 1
    fi
    
    if ! command -v curl &> /dev/null; then
        log_error "curl 未安装，请先安装 curl"
        exit 1
    fi
    
    if ! command -v cast &> /dev/null; then
        log_error "cast 未安装，请先安装 Foundry"
        exit 1
    fi
    
    log_success "所有依赖已安装"
}

# 检查 Anvil 是否运行
check_anvil() {
    log_info "检查 Anvil 节点状态..."
    
    if ! curl -s --max-time 10 -X POST \
        -H "Content-Type: application/json" \
        -d '{"jsonrpc":"2.0","method":"eth_blockNumber","params":[],"id":1}' \
        http://localhost:8545 > /dev/null; then
        log_error "Anvil 节点未运行或无法连接"
        exit 1
    fi
    
    log_success "Anvil 节点运行正常"
}

# 部署代币
deploy_tokens() {
    log_info "部署测试代币..."
    
    if [ ! -f "out/SimpleERC20.sol/SimpleERC20.json" ]; then
        log_error "SimpleERC20.json 文件不存在，请先编译合约"
        exit 1
    fi
    
    # 部署 mUSDC
    log_info "部署 mUSDC 代币..."
    local musdc_output=$(cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 --create $(cat out/SimpleERC20.sol/SimpleERC20.json | jq -r '.bytecode.object') "constructor(uint256,string,string,uint8)" 100000000000 "Mock USDC" "mUSDC" 6 2>&1)
    local musdc_address=$(echo "$musdc_output" | grep -i "contractAddress" | awk '{print $2}')
    
    if [ -z "$musdc_address" ] || [ "$musdc_address" = "null" ]; then
        log_error "mUSDC 代币部署失败"
        log_debug "部署输出: $musdc_output"
        exit 1
    fi
    log_success "mUSDC 代币地址: $musdc_address"
    
    # 部署 mDAI
    log_info "部署 mDAI 代币..."
    local mdai_output=$(cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 --create $(cat out/SimpleERC20.sol/SimpleERC20.json | jq -r '.bytecode.object') "constructor(uint256,string,string,uint8)" 10000000000000000000000 "Mock DAI" "mDAI" 18 2>&1)
    local mdai_address=$(echo "$mdai_output" | grep -i "contractAddress" | awk '{print $2}')
    
    if [ -z "$mdai_address" ] || [ "$mdai_address" = "null" ]; then
        log_error "mDAI 代币部署失败"
        log_debug "部署输出: $mdai_output"
        exit 1
    fi
    log_success "mDAI 代币地址: $mdai_address"
    
    # 设置全局变量
    MUSDC_ADDRESS="$musdc_address"
    MDAI_ADDRESS="$mdai_address"
    
    log_info "代币地址已设置:"
    log_info "  MUSDC_ADDRESS: $MUSDC_ADDRESS"
    log_info "  MDAI_ADDRESS: $MDAI_ADDRESS"
}

# 查询代币余额
get_token_balance() {
    local token_address=$1
    local user_address=$2
    
    local balance=$(cast call "$token_address" "balanceOf(address)" "$user_address" --rpc-url http://localhost:8545 2>/dev/null)
    if [ $? -eq 0 ] && [ -n "$balance" ] && [ "$balance" != "0x" ]; then
        echo "$balance"
    else
        echo "0"
    fi
}

# 显示余额信息
show_balances() {
    local label=$1
    log_header "$label"
    
    local eth_balance=$(cast balance "$USER_ADDRESS" --rpc-url http://localhost:8545 2>/dev/null)
    log_info "ETH 余额: $(cast to-unit $eth_balance ether) ETH"
    
    if [ -n "$MUSDC_ADDRESS" ]; then
        local musdc_balance=$(get_token_balance "$MUSDC_ADDRESS" "$USER_ADDRESS")
        log_info "mUSDC 余额: $(cast to-unit $musdc_balance 6) mUSDC"
    fi
    
    if [ -n "$MDAI_ADDRESS" ]; then
        local mdai_balance=$(get_token_balance "$MDAI_ADDRESS" "$USER_ADDRESS")
        log_info "mDAI 余额: $(cast to-unit $mdai_balance 18) mDAI"
    fi
}

# 测试代币授权
test_token_approval() {
    local token_address=$1
    local spender_address=$2
    local amount=$3
    local token_name=$4
    
    log_info "测试 $token_name 授权..."
    
    cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 "$token_address" "approve(address,uint256)" "$spender_address" "$amount" >/dev/null 2>&1
    
    if [ $? -eq 0 ]; then
        log_success "$token_name 授权成功"
    else
        log_error "$token_name 授权失败"
        return 1
    fi
}

# 创建或获取交易对
create_or_get_pair() {
    local token_a=$1
    local token_b=$2
    
    log_info "创建或获取交易对: $token_a <-> $token_b"
    
    # 首先尝试获取已存在的交易对
    local existing_pair=$(cast call "$FACTORY_ADDRESS" "getPair(address,address)" "$token_a" "$token_b" --rpc-url http://localhost:8545 2>/dev/null)
    
    # 清理地址格式
    existing_pair=$(echo "$existing_pair" | sed 's/0x000000000000000000000000/0x/')
    
    if [ -n "$existing_pair" ] && [ "$existing_pair" != "0x0000000000000000000000000000000000000000" ] && [ "$existing_pair" != "0x" ]; then
        log_success "交易对已存在，地址: $existing_pair"
        PAIR_ADDRESS="$existing_pair"
        echo "$existing_pair"
        return 0
    fi
    
    # 如果不存在，则创建新的交易对
    log_info "交易对不存在，正在创建..."
    local pair_output=$(cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 \
        "$FACTORY_ADDRESS" "createPair(address,address)" "$token_a" "$token_b" 2>&1)
    
    # 等待一个区块确认
    log_info "等待交易确认..."
    sleep 2
    
    # 创建后重新查询交易对地址
    local pair_result=$(cast call "$FACTORY_ADDRESS" "getPair(address,address)" "$token_a" "$token_b" --rpc-url http://localhost:8545 2>/dev/null)
    
    # 清理地址格式
    pair_result=$(echo "$pair_result" | sed 's/0x000000000000000000000000/0x/')
    
    if [ -n "$pair_result" ] && [ "$pair_result" != "0x0000000000000000000000000000000000000000" ] && [ "$pair_result" != "0x" ]; then
        log_success "交易对创建成功，地址: $pair_result"
        PAIR_ADDRESS="$pair_result"
        echo "$pair_result"
        return 0
    else
        log_error "交易对创建失败"
        log_debug "创建输出: $pair_output"
        log_debug "查询结果: $pair_result"
        return 1
    fi
}

# 查询池子储备量
get_pair_reserves() {
    local pair_address=$1
    
    if [ -z "$pair_address" ] || [ "$pair_address" = "null" ] || [ "$pair_address" = "0x" ]; then
        log_warning "交易对地址为空，无法查询储备量"
        return 1
    fi
    
    log_info "查询交易对储备量: $pair_address"
    
    local reserves_output=$(cast call "$pair_address" "getReserves()" --rpc-url http://localhost:8545 2>&1)
    
    if echo "$reserves_output" | grep -q "Contract code is empty"; then
        log_warning "交易对合约代码为空，储备量为0"
        log_info "储备量信息:"
        log_info "  Reserve0 (mUSDC): 0 mUSDC"
        log_info "  Reserve1 (mDAI): 0 mDAI"
        log_info "  当前价格: 无（储备量为0）"
        echo "0,0,0"
        return 0
    elif [ $? -eq 0 ] && [ -n "$reserves_output" ] && [ "$reserves_output" != "0x" ]; then
        # 解析十六进制数据
        if echo "$reserves_output" | grep -q "^0x[0-9a-fA-F]*$"; then
            local reserve0="0x$(echo "$reserves_output" | cut -c3-66)"
            local reserve1="0x$(echo "$reserves_output" | cut -c67-130)"
            local block_timestamp="0x$(echo "$reserves_output" | cut -c131-194)"
        else
            local reserve0=$(echo "$reserves_output" | cut -d',' -f1)
            local reserve1=$(echo "$reserves_output" | cut -d',' -f2)
            local block_timestamp=$(echo "$reserves_output" | cut -d',' -f3)
        fi
        
        log_info "储备量信息:"
        # 检查哪个是 mUSDC (6位小数) 哪个是 mDAI (18位小数)
        local reserve0_dec_6=$(cast to-unit $reserve0 6 2>/dev/null | awk '{print $1}')
        local reserve0_dec_18=$(cast to-unit $reserve0 18 2>/dev/null | awk '{print $1}')
        local reserve1_dec_6=$(cast to-unit $reserve1 6 2>/dev/null | awk '{print $1}')
        local reserve1_dec_18=$(cast to-unit $reserve1 18 2>/dev/null | awk '{print $1}')
        
        # 判断哪个是 mUSDC (6位小数) 哪个是 mDAI (18位小数)
        local musdc_reserve=""
        local mdai_reserve=""
        
        # 调试输出
        log_debug "Reserve0 6位小数: $reserve0_dec_6"
        log_debug "Reserve0 18位小数: $reserve0_dec_18"
        log_debug "Reserve1 6位小数: $reserve1_dec_6"
        log_debug "Reserve1 18位小数: $reserve1_dec_18"
        
        # 判断逻辑：比较原始数值的大小来确定代币类型
        local reserve0_raw=$(echo "$reserve0" | sed 's/0x//')
        local reserve1_raw=$(echo "$reserve1" | sed 's/0x//')
        
        # 将十六进制转换为十进制进行比较
        local reserve0_dec=$(printf "%d" "$reserve0" 2>/dev/null || echo "0")
        local reserve1_dec=$(printf "%d" "$reserve1" 2>/dev/null || echo "0")
        
        # 如果 reserve0 的数值更大，说明它是 mDAI (18位小数)，reserve1 是 mUSDC (6位小数)
        if [ "$reserve0_dec" -gt "$reserve1_dec" ]; then
            log_info "  Reserve0 (mDAI): $reserve0_dec_18 mDAI"
            log_info "  Reserve1 (mUSDC): $reserve1_dec_6 mUSDC"
            musdc_reserve="$reserve1_dec_6"
            mdai_reserve="$reserve0_dec_18"
            log_debug "判断: Reserve0是mDAI, Reserve1是mUSDC"
        else
            log_info "  Reserve0 (mUSDC): $reserve0_dec_6 mUSDC"
            log_info "  Reserve1 (mDAI): $reserve1_dec_18 mDAI"
            musdc_reserve="$reserve0_dec_6"
            mdai_reserve="$reserve1_dec_18"
            log_debug "判断: Reserve0是mUSDC, Reserve1是mDAI"
        fi
        
        # 计算和显示价格信息
        if [ -n "$musdc_reserve" ] && [ -n "$mdai_reserve" ] && [ "$musdc_reserve" != "0" ] && [ "$mdai_reserve" != "0" ]; then
            local price_musdc_to_mdai=$(echo "scale=6; $mdai_reserve / $musdc_reserve" | bc -l 2>/dev/null || echo "0")
            local price_mdai_to_musdc=$(echo "scale=6; $musdc_reserve / $mdai_reserve" | bc -l 2>/dev/null || echo "0")
            log_info "  价格信息:"
            log_info "    1 mUSDC = $price_musdc_to_mdai mDAI"
            log_info "    1 mDAI = $price_mdai_to_musdc mUSDC"
        else
            log_info "  价格信息: 无法计算（储备量为0）"
        fi
        
        log_info "  最后更新时间戳: $block_timestamp"
        
        echo "$reserve0,$reserve1,$block_timestamp"
        return 0
    else
        # 尝试解析十六进制数据
        if echo "$reserves_output" | grep -q "^0x[0-9a-fA-F]*$"; then
            local reserve0="0x$(echo "$reserves_output" | cut -c3-66)"
            local reserve1="0x$(echo "$reserves_output" | cut -c67-130)"
            local block_timestamp="0x$(echo "$reserves_output" | cut -c131-194)"
            
            log_info "储备量信息:"
            # 检查哪个是 mUSDC (6位小数) 哪个是 mDAI (18位小数)
            local reserve0_dec_6=$(cast to-unit $reserve0 6 2>/dev/null | awk '{print $1}')
            local reserve0_dec_18=$(cast to-unit $reserve0 18 2>/dev/null | awk '{print $1}')
            local reserve1_dec_6=$(cast to-unit $reserve1 6 2>/dev/null | awk '{print $1}')
            local reserve1_dec_18=$(cast to-unit $reserve1 18 2>/dev/null | awk '{print $1}')
            
            # 判断哪个是 mUSDC (6位小数) 哪个是 mDAI (18位小数)
            local musdc_reserve=""
            local mdai_reserve=""
            
            # 调试输出
            log_debug "Reserve0 6位小数: $reserve0_dec_6"
            log_debug "Reserve0 18位小数: $reserve0_dec_18"
            log_debug "Reserve1 6位小数: $reserve1_dec_6"
            log_debug "Reserve1 18位小数: $reserve1_dec_18"
            
            # 判断逻辑：比较原始数值的大小来确定代币类型
            local reserve0_raw=$(echo "$reserve0" | sed 's/0x//')
            local reserve1_raw=$(echo "$reserve1" | sed 's/0x//')
            
            # 将十六进制转换为十进制进行比较
            local reserve0_dec=$(printf "%d" "$reserve0" 2>/dev/null || echo "0")
            local reserve1_dec=$(printf "%d" "$reserve1" 2>/dev/null || echo "0")
            
            # 如果 reserve0 的数值更大，说明它是 mDAI (18位小数)，reserve1 是 mUSDC (6位小数)
            if [ "$reserve0_dec" -gt "$reserve1_dec" ]; then
                log_info "  Reserve0 (mDAI): $reserve0_dec_18 mDAI"
                log_info "  Reserve1 (mUSDC): $reserve1_dec_6 mUSDC"
                musdc_reserve="$reserve1_dec_6"
                mdai_reserve="$reserve0_dec_18"
                log_debug "判断: Reserve0是mDAI, Reserve1是mUSDC"
            else
                log_info "  Reserve0 (mUSDC): $reserve0_dec_6 mUSDC"
                log_info "  Reserve1 (mDAI): $reserve1_dec_18 mDAI"
                musdc_reserve="$reserve0_dec_6"
                mdai_reserve="$reserve1_dec_18"
                log_debug "判断: Reserve0是mUSDC, Reserve1是mDAI"
            fi
            
            # 计算和显示价格信息
            if [ -n "$musdc_reserve" ] && [ -n "$mdai_reserve" ] && [ "$musdc_reserve" != "0" ] && [ "$mdai_reserve" != "0" ]; then
                local price_musdc_to_mdai=$(echo "scale=6; $mdai_reserve / $musdc_reserve" | bc -l 2>/dev/null || echo "0")
                local price_mdai_to_musdc=$(echo "scale=6; $musdc_reserve / $mdai_reserve" | bc -l 2>/dev/null || echo "0")
                log_info "  价格信息:"
                log_info "    1 mUSDC = $price_musdc_to_mdai mDAI"
                log_info "    1 mDAI = $price_mdai_to_musdc mUSDC"
            else
                log_info "  价格信息: 无法计算（储备量为0）"
            fi
            
            log_info "  最后更新时间戳: $block_timestamp"
            
            echo "$reserve0,$reserve1,$block_timestamp"
            return 0
        else
            log_warning "查询储备量失败: $reserves_output"
            log_info "储备量信息:"
            log_info "  Reserve0 (mUSDC): 0 mUSDC"
            log_info "  Reserve1 (mDAI): 0 mDAI"
            log_info "  当前价格: 无（储备量为0）"
            echo "0,0,0"
            return 0
        fi
    fi
}

# 显示池子信息
show_pair_info() {
    local label=$1
    log_header "$label"
    
    if [ -n "$PAIR_ADDRESS" ] && [ "$PAIR_ADDRESS" != "null" ] && [ "$PAIR_ADDRESS" != "0x" ]; then
        log_info "代币-代币交易对信息:"
        get_pair_reserves "$PAIR_ADDRESS"
    else
        log_warning "代币-代币交易对地址未设置或不存在"
    fi
}

# 显示价格信息
show_price_info() {
    local label=$1
    log_header "$label"
    
    if [ -n "$PAIR_ADDRESS" ] && [ "$PAIR_ADDRESS" != "null" ] && [ "$PAIR_ADDRESS" != "0x" ]; then
        log_info "当前价格信息:"
        local reserves_output=$(cast call "$PAIR_ADDRESS" "getReserves()" --rpc-url http://localhost:8545 2>&1)
        
        if echo "$reserves_output" | grep -q "Contract code is empty"; then
            log_warning "交易对合约代码为空，无法获取价格信息"
            return 1
        elif echo "$reserves_output" | grep -q "^0x[0-9a-fA-F]*$"; then
            local reserve0="0x$(echo "$reserves_output" | cut -c3-66)"
            local reserve1="0x$(echo "$reserves_output" | cut -c67-130)"
            
            # 检查哪个是 mUSDC (6位小数) 哪个是 mDAI (18位小数)
            local reserve0_dec_6=$(cast to-unit $reserve0 6 2>/dev/null | awk '{print $1}')
            local reserve0_dec_18=$(cast to-unit $reserve0 18 2>/dev/null | awk '{print $1}')
            local reserve1_dec_6=$(cast to-unit $reserve1 6 2>/dev/null | awk '{print $1}')
            local reserve1_dec_18=$(cast to-unit $reserve1 18 2>/dev/null | awk '{print $1}')
            
            local musdc_reserve=""
            local mdai_reserve=""
            
            # 调试输出
            log_debug "Reserve0 6位小数: $reserve0_dec_6"
            log_debug "Reserve0 18位小数: $reserve0_dec_18"
            log_debug "Reserve1 6位小数: $reserve1_dec_6"
            log_debug "Reserve1 18位小数: $reserve1_dec_18"
            
            # 判断逻辑：mUSDC 应该是较小的数值（1000），mDAI 也是较小的数值（1000）
            # 由于精度不同，我们需要比较原始数值的大小
            local reserve0_raw=$(echo "$reserve0" | sed 's/0x//')
            local reserve1_raw=$(echo "$reserve1" | sed 's/0x//')
            
            # 将十六进制转换为十进制进行比较
            local reserve0_dec=$(printf "%d" "$reserve0" 2>/dev/null || echo "0")
            local reserve1_dec=$(printf "%d" "$reserve1" 2>/dev/null || echo "0")
            
            # 如果 reserve0 的数值更大，说明它是 mDAI (18位小数)，reserve1 是 mUSDC (6位小数)
            if [ "$reserve0_dec" -gt "$reserve1_dec" ]; then
                musdc_reserve="$reserve1_dec_6"
                mdai_reserve="$reserve0_dec_18"
                log_debug "判断: Reserve0是mDAI, Reserve1是mUSDC"
            else
                musdc_reserve="$reserve0_dec_6"
                mdai_reserve="$reserve1_dec_18"
                log_debug "判断: Reserve0是mUSDC, Reserve1是mDAI"
            fi
            
            if [ -n "$musdc_reserve" ] && [ -n "$mdai_reserve" ] && [ "$musdc_reserve" != "0" ] && [ "$mdai_reserve" != "0" ]; then
                local price_musdc_to_mdai=$(echo "scale=6; $mdai_reserve / $musdc_reserve" | bc -l 2>/dev/null || echo "0")
                local price_mdai_to_musdc=$(echo "scale=6; $musdc_reserve / $mdai_reserve" | bc -l 2>/dev/null || echo "0")
                log_info "  💰 1 mUSDC = $price_musdc_to_mdai mDAI"
                log_info "  💰 1 mDAI = $price_mdai_to_musdc mUSDC"
                log_info "  📊 池子储备: $musdc_reserve mUSDC / $mdai_reserve mDAI"
            else
                log_warning "无法计算价格信息（储备量为0）"
            fi
        else
            log_warning "无法获取储备量信息"
        fi
    else
        log_warning "交易对地址未设置或不存在"
    fi
}

# 添加流动性（代币到代币）
add_liquidity() {
    local token_a=$1
    local token_b=$2
    local amount_a=$3
    local amount_b=$4
    
    log_info "添加代币-代币流动性: $amount_a $token_a + $amount_b $token_b"
    
    # 授权代币A - 使用足够大的授权金额
    local approval_amount_a="2000000000"  # 2000 mUSDC
    cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 \
        "$token_a" "approve(address,uint256)" "$ROUTER_ADDRESS" "$approval_amount_a" >/dev/null 2>&1
    
    # 授权代币B - 使用足够大的授权金额
    local approval_amount_b="2000000000000000000000"  # 2000 mDAI
    cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 \
        "$token_b" "approve(address,uint256)" "$ROUTER_ADDRESS" "$approval_amount_b" >/dev/null 2>&1
    
    # 计算最小数量（5% 滑点）
    local amount_a_min=950000000  # 950 mUSDC (5% 滑点)
    local amount_b_min=1900000000000000000000  # 1900 mDAI (5% 滑点)
    
    local deadline=$(($(date +%s) + 300))
    
    # 添加流动性
    local add_liquidity_output=$(cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 \
        "$ROUTER_ADDRESS" "addLiquidity(address,address,uint256,uint256,uint256,uint256,address,uint256)" \
        "$token_a" "$token_b" "$amount_a" "$amount_b" "$amount_a_min" "$amount_b_min" "$USER_ADDRESS" "$deadline" 2>&1)
    
    if echo "$add_liquidity_output" | grep -q "INSUFFICIENT_LIQUIDITY\|execution reverted\|Error:"; then
        log_error "代币-代币流动性添加失败"
        log_debug "添加流动性输出: $add_liquidity_output"
        return 1
    elif echo "$add_liquidity_output" | grep -q "blockHash\|Transaction:"; then
        log_success "代币-代币流动性添加成功"
        return 0
    else
        log_error "代币-代币流动性添加失败"
        log_debug "添加流动性输出: $add_liquidity_output"
        return 1
    fi
}

# 代币到代币兑换
swap_tokens_for_tokens() {
    local token_in=$1
    local token_out=$2
    local amount_in=$3
    local min_amount_out=$4
    
    log_info "执行代币兑换: $amount_in $token_in -> $token_out"
    
    # 授权输入代币
    test_token_approval "$token_in" "$ROUTER_ADDRESS" "$amount_in" "Input Token"
    
    # 构建路径
    local path="[$token_in,$token_out]"
    local deadline=$(($(date +%s) + 300))
    
    # 执行兑换
    cast send --private-key "$PRIVATE_KEY" --rpc-url http://localhost:8545 \
        "$ROUTER_ADDRESS" "swapExactTokensForTokens(uint256,uint256,address[],address,uint256)" \
        "$amount_in" "$min_amount_out" "$path" "$USER_ADDRESS" "$deadline" >/dev/null 2>&1
    
    if [ $? -eq 0 ]; then
        log_success "代币兑换成功"
        return 0
    else
        log_error "代币兑换失败"
        return 1
    fi
}

# 主函数
main() {
    log_header "Uniswap V2 最终修复测试"
    log_info "路由器合约地址: $ROUTER_ADDRESS"
    log_info "工厂合约地址: $FACTORY_ADDRESS"
    log_info "用户地址: $USER_ADDRESS"
    log_info "=================================="
    
    # 检查依赖
    check_dependencies
    check_anvil
    
    # 部署代币
    log_header "部署测试代币"
    deploy_tokens
    
    # 显示初始余额
    show_balances "初始余额"
    
    # 测试代币授权
    log_header "测试代币授权功能"
    test_token_approval "$MUSDC_ADDRESS" "$ROUTER_ADDRESS" "2000000000" "mUSDC"
    test_token_approval "$MDAI_ADDRESS" "$ROUTER_ADDRESS" "2000000000000000000000" "mDAI"
    show_balances "授权后余额"
    
    # 创建或获取交易对
    log_header "创建或获取 Uniswap V2 交易对"
    create_or_get_pair "$MUSDC_ADDRESS" "$MDAI_ADDRESS"
    
    # 添加流动性
    log_header "添加流动性"
    # 要实现 1 mUSDC = 2 mDAI 的价格，需要调整储备量比例
    # 如果 mUSDC 储备量是 1000，那么 mDAI 储备量应该是 2000
    local liquidity_amount_a=1000000000  # 1,000 mUSDC (6位小数)
    local liquidity_amount_b=2000000000000000000000  # 2,000 mDAI (18位小数)
    add_liquidity "$MUSDC_ADDRESS" "$MDAI_ADDRESS" "$liquidity_amount_a" "$liquidity_amount_b"
    
    if [ $? -eq 0 ]; then
        log_success "流动性添加成功"
        show_balances "添加流动性后余额"
        show_pair_info "添加流动性后池子信息"
        
        # 测试兑换功能
        log_header "测试代币兑换"
        local swap_amount=100000000  # 100 mUSDC
        local min_amount_out=80000000000000000000  # 80 mDAI (保守滑点)
        
        # 显示兑换前价格
        show_price_info "兑换前价格信息"
        
        swap_tokens_for_tokens "$MUSDC_ADDRESS" "$MDAI_ADDRESS" "$swap_amount" "$min_amount_out"
        
        if [ $? -eq 0 ]; then
            log_success "代币兑换成功"
            show_balances "兑换后余额"
            show_price_info "兑换后价格信息"
            show_pair_info "兑换后池子信息"
        fi
        
        log_success "=================================="
        log_success "Uniswap V2 最终修复测试完成！"
        log_info "已测试的功能："
        log_info "  ✅ 代币部署和基本功能"
        log_info "  ✅ 代币授权"
        log_info "  ✅ 交易对创建"
        log_info "  ✅ 流动性添加"
        log_info "  ✅ 代币到代币兑换"
        log_info "  ✅ 池子信息显示"
        log_info "所有功能均正常工作！"
    else
        log_error "流动性添加失败，跳过后续测试"
    fi
}

# 运行主函数
main "$@"
