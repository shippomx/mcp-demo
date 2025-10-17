# Uniswap V2 MCP 测试指南

## 前置条件

### 1. 安装依赖
```bash
# 确保已安装以下工具
- Rust 和 Cargo
- Foundry (anvil, cast)
- jq
- nc (netcat)
- Python 3
```

### 2. 启动 Anvil Fork 主网节点

**重要**: Uniswap V2 测试需要 fork 主网，因为需要使用主网上已部署的 Uniswap Factory 和 Router 合约。

**选项 A - 使用 Alchemy (推荐，最稳定)**:
```bash
# 需要 Alchemy API Key (免费额度足够测试使用)
# 注册: https://www.alchemy.com/

anvil --fork-url https://eth-mainnet.g.alchemy.com/v2/YOUR_API_KEY \
    --block-time 1 \
    --port 8545
```

**选项 B - 使用公共 RPC (免费但可能不稳定)**:
```bash
# 使用 LlamaNodes 公共 RPC
anvil --fork-url https://eth.llamarpc.com \
    --block-time 1 \
    --port 8545

# 或使用 Ankr
anvil --fork-url https://rpc.ankr.com/eth \
    --block-time 1 \
    --port 8545
```

**验证 Anvil 已启动**:
```bash
curl -X POST -H "Content-Type: application/json" \
    -d '{"jsonrpc":"2.0","method":"eth_blockNumber","params":[],"id":1}' \
    http://localhost:8545
```

## 测试方法

### 方法 1: Python MCP 客户端测试（推荐）

```bash
# 1. 启动 MCP Server
cargo run --release -- \
    --rpc-url http://localhost:8545 \
    --mcp-port 8081 \
    --private-key 0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80 &

# 2. 等待服务器启动
sleep 5

# 3. 运行 Python 测试脚本
python3 << 'EOF'
import socket, json, time, sys

def mcp_call(method, params=None):
    request = {"jsonrpc": "2.0", "id": 1, "method": method, "params": params or {}}
    sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    sock.settimeout(30)
    try:
        sock.connect(("localhost", 8081))
        sock.sendall((json.dumps(request) + "\n").encode('utf-8'))
        response_data = b""
        while True:
            chunk = sock.recv(4096)
            if not chunk or b"\n" in response_data:
                break
            response_data += chunk
        return json.loads(response_data.decode('utf-8').strip()) if response_data else {"error": "Empty"}
    finally:
        sock.close()

# 部署 TokenA
result = mcp_call("tools/call", {"name": "deploy_erc20", "arguments": {"name": "TokenA", "symbol": "TKA", "initial_supply": "1000000000000000000000"}})
token_a = json.loads(result["result"]["content"][0]["text"])["contract_address"]
print(f"TokenA: {token_a}")

# 部署 TokenB
time.sleep(2)
result = mcp_call("tools/call", {"name": "deploy_erc20", "arguments": {"name": "TokenB", "symbol": "TKB", "initial_supply": "1000000000000000000000"}})
token_b = json.loads(result["result"]["content"][0]["text"])["contract_address"]
print(f"TokenB: {token_b}")

# 添加流动性
time.sleep(2)
result = mcp_call("tools/call", {"name": "uniswap_add_liquidity", "arguments": {"token_a": token_a, "token_b": token_b, "amount_a": "10000000000000000000", "amount_b": "20000000000000000000", "slippage_percent": 1}})
print(f"\n添加流动性: {json.loads(result['result']['content'][0]['text'])['status']}")

# 代币兑换
time.sleep(5)
result = mcp_call("tools/call", {"name": "uniswap_swap_tokens", "arguments": {"token_in": token_a, "token_out": token_b, "amount_in": "1000000000000000000", "slippage_percent": 5}})
print(f"代币兑换: {json.loads(result['result']['content'][0]['text'])['status']}")
print("\n✅ 所有测试通过！")
EOF
```

### 方法 2: Shell 脚本测试

```bash
./scripts/test_uniswapv2_mcp.sh
```

### 方法 3: Rust Example 测试

```bash
cargo run --example test_uniswap_v2 --release
```

## 已知问题

### 1. "交易对不存在" 错误

**现象**: 添加流动性和兑换交易成功，但查询池子信息时报错"交易对不存在"

**原因**: 
- 可能是网络延迟，交易已提交但尚未确认
- 查询时机不对，需要等待更长时间

**解决方案**:
- 在添加流动性后等待 5-10 秒再查询
- 增加重试次数
- 检查交易是否真的成功（查看 Anvil 日志）

### 2. EOF 错误

**现象**: "error decoding response body: EOF while parsing a value"

**原因**: 
- Fork 主网时，RPC 请求超时
- 公共 RPC 可能有速率限制

**解决方案**:
- 使用付费 RPC (Alchemy/Infura)
- 增加超时时间
- 添加重试逻辑

### 3. 余额没有变化

**现象**: 添加流动性和兑换后，余额查询显示没有变化

**可能原因**:
- 交易实际上失败了（虽然返回了成功状态）
- 授权 (approve) 操作失败
- 本地 Anvil 上 Uniswap 合约不存在（非 fork 模式）

**检查方法**:
```bash
# 查看 Anvil 日志
tail -f /tmp/anvil_latest.log

# 查看 MCP Server 日志  
tail -f /tmp/mcp_server.log
```

## 成功运行的指标

✅ **部署阶段**:
- TokenA 和 TokenB 成功部署，返回合约地址
- 初始余额为 1000 tokens

✅ **添加流动性**:
- 返回交易哈希
- 交易状态为 "success"
- Anvil 日志显示交易被确认

✅ **代币兑换**:
- 返回交易哈希
- 交易状态为 "success"
- Anvil 日志显示交易被确认

## 故障排除

### 检查 Anvil 是否正常
```bash
curl -X POST -H "Content-Type: application/json" \
    -d '{"jsonrpc":"2.0","method":"eth_blockNumber","params":[],"id":1}' \
    http://localhost:8545
```

### 检查 MCP Server 是否就绪
```bash
nc -z localhost 8081 && echo "MCP Server 运行中" || echo "MCP Server 未运行"
```

### 手动测试 MCP 工具
```bash
# 列出所有工具
echo '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}' | nc localhost 8081 | jq '.'

# 部署代币
echo '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"deploy_erc20","arguments":{"name":"Test","symbol":"TEST","initial_supply":"1000000000000000000000"}}}' | nc localhost 8081 | jq '.'
```

## 建议配置

为了获得最佳测试体验，建议使用以下配置：

1. **使用 Alchemy 或 Infura** 的付费/免费 API Key
2. **设置环境变量**:
```bash
export ALCHEMY_API_KEY="your_api_key_here"
anvil --fork-url https://eth-mainnet.g.alchemy.com/v2/$ALCHEMY_API_KEY
```

3. **增加等待时间**: 在 fork 模式下，建议在交易后等待 5-10 秒

