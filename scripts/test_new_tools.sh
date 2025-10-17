#!/bin/bash

# 测试新增的 MCP 工具：get_balance 和 get_token_price
#
# 使用方法:
#   1. 启动 Anvil fork 节点: anvil --fork-url <RPC_URL>
#   2. 启动 MCP 服务器: cargo run -- --private-key <PRIVATE_KEY>
#   3. 运行本脚本: ./scripts/test_new_tools.sh

set -e

MCP_HOST="localhost"
MCP_PORT="8081"
TEST_ADDRESS="0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266"  # Anvil 默认测试地址
WETH_ADDRESS="0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"  # 主网 WETH 地址
USDC_ADDRESS="0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"  # 主网 USDC 地址

echo "========================================"
echo "测试新增的 MCP 工具"
echo "========================================"
echo ""

# 测试 MCP 服务器是否运行
echo "1. 检查 MCP 服务器状态..."
if ! nc -z $MCP_HOST $MCP_PORT 2>/dev/null; then
    echo "❌ MCP 服务器未运行在 $MCP_HOST:$MCP_PORT"
    echo "请先启动 MCP 服务器："
    echo "  cargo run -- --private-key <PRIVATE_KEY>"
    exit 1
fi
echo "✅ MCP 服务器运行中"
echo ""

# 测试查询 ETH 余额
echo "2. 测试查询 ETH 余额..."
ETH_BALANCE=$(echo "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"get_balance\",\"arguments\":{\"address\":\"$TEST_ADDRESS\"}}}" | \
    nc $MCP_HOST $MCP_PORT 2>/dev/null | jq -r '.result.content[0].text' 2>/dev/null || echo "")

if [ -n "$ETH_BALANCE" ]; then
    echo "✅ 成功查询 ETH 余额"
    echo "$ETH_BALANCE" | jq '.' 2>/dev/null || echo "$ETH_BALANCE"
else
    echo "❌ 查询 ETH 余额失败"
fi
echo ""

# 测试查询 WETH 价格（相对于 WETH，应该是 1）
echo "3. 测试查询代币价格（WETH/WETH，应该不存在交易对）..."
WETH_PRICE=$(echo "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"get_token_price\",\"arguments\":{\"token_address\":\"$WETH_ADDRESS\",\"quote_token\":\"$WETH_ADDRESS\"}}}" | \
    nc $MCP_HOST $MCP_PORT 2>/dev/null | jq -r '.result // .error' 2>/dev/null || echo "")

if [ -n "$WETH_PRICE" ]; then
    echo "返回结果："
    echo "$WETH_PRICE" | jq '.' 2>/dev/null || echo "$WETH_PRICE"
else
    echo "❌ 查询失败"
fi
echo ""

# 测试查询 USDC/WETH 价格（这是一个真实的交易对）
echo "4. 测试查询代币价格（USDC/WETH）..."
USDC_PRICE=$(echo "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"get_token_price\",\"arguments\":{\"token_address\":\"$USDC_ADDRESS\",\"quote_token\":\"$WETH_ADDRESS\",\"decimals_token\":6,\"decimals_quote\":18}}}" | \
    nc $MCP_HOST $MCP_PORT 2>/dev/null | jq -r '.result.content[0].text' 2>/dev/null || echo "")

if [ -n "$USDC_PRICE" ]; then
    echo "✅ 成功查询 USDC/WETH 价格"
    echo "$USDC_PRICE" | jq '.' 2>/dev/null || echo "$USDC_PRICE"
else
    echo "⚠️  查询 USDC/WETH 价格失败（可能 fork 节点未启动或交易对不存在）"
fi
echo ""

# 测试列出所有工具
echo "5. 测试列出所有 MCP 工具..."
TOOLS=$(echo '{"jsonrpc":"2.0","id":4,"method":"tools/list","params":{}}' | \
    nc $MCP_HOST $MCP_PORT 2>/dev/null | jq -r '.result.tools | length' 2>/dev/null || echo "0")

if [ "$TOOLS" = "13" ]; then
    echo "✅ 工具总数正确：13 个"
else
    echo "❌ 工具总数错误：期望 13 个，实际 $TOOLS 个"
fi

# 检查是否包含新工具
TOOL_NAMES=$(echo '{"jsonrpc":"2.0","id":5,"method":"tools/list","params":{}}' | \
    nc $MCP_HOST $MCP_PORT 2>/dev/null | jq -r '.result.tools[].name' 2>/dev/null | grep -E '(get_balance|get_token_price)' | wc -l || echo "0")

if [ "$TOOL_NAMES" -ge "2" ]; then
    echo "✅ 包含新工具：get_balance 和 get_token_price"
else
    echo "❌ 缺少新工具"
fi
echo ""

echo "========================================"
echo "测试完成"
echo "========================================"
echo ""
echo "总结："
echo "- get_balance: 查询 ETH 和 ERC20 代币余额"
echo "- get_token_price: 从 Uniswap V2 获取代币价格"
echo "- 工具总数: 13 个"
echo ""
echo "注意："
echo "- 查询代币价格需要 fork 主网的 Anvil 节点"
echo "- 如果价格查询失败，请确保使用 fork 模式启动 Anvil"

